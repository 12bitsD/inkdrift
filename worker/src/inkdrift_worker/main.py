import asyncio
import ipaddress
import json
import math
import os
import sys
from collections.abc import Mapping
from typing import Any
from urllib.parse import urlparse

from nextloop import AnthropicProvider, ModelProvider, OpenAIProvider, ProviderError

from .generation import (
    GENERIC_PROVIDER_ERROR,
    generate_svg,
    judge_svg,
    provider_error_message,
)
from .responses import (
    OPENAI_ROUTES,
    ROUTE_AUTO,
    ROUTE_CHAT_COMPLETIONS,
    ROUTE_RESPONSES,
    AutoOpenAIProvider,
    OpenAIResponsesProvider,
)

# A refine-round prompt embeds the previous SVG (up to svg.MAX_SVG_BYTES,
# 4 MiB). JSON escaping can double that, so leave headroom for a worst-case
# 2x-escaped SVG plus brief and request overhead; anything larger is
# rejected rather than read without bound.
MAX_REQUEST_BYTES = 12 * 1024 * 1024
MAX_EXTRA_BODY_CHARS = 32_768
REASONING_EFFORTS = frozenset({"none", "minimal", "low", "medium", "high", "xhigh"})
ANTHROPIC_THINKING_MODES = frozenset({"default", "enabled", "disabled"})
SAMPLING_PARAMETER_KEYS = ("temperature", "top_p", "top_k")
OPTIONAL_INPUT_KEYS = (
    "temperature",
    "topP",
    "topK",
    "reasoningEffort",
    "anthropicThinking",
    "thinkingBudgetTokens",
    "extraBody",
)
UNSAFE_OBJECT_KEYS = frozenset({"__proto__", "constructor", "prototype"})
RESERVED_EXTRA_BODY_KEYS = frozenset(
    {
        "model",
        "messages",
        "input",
        "instructions",
        "system",
        "stream",
        "tools",
        "max_tokens",
        "max_output_tokens",
    }
    | UNSAFE_OBJECT_KEYS
)


def string(value: Any, *, nonempty: bool = False) -> str:
    if not isinstance(value, str) or (nonempty and not value.strip()):
        raise ValueError("invalid string")
    return value


def integer(value: Any, minimum: int, maximum: int) -> int:
    if type(value) is not int or not minimum <= value <= maximum:
        raise ValueError("invalid integer")
    return value


def number(value: Any, minimum: float, maximum: float) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValueError("invalid number")
    result = float(value)
    if not math.isfinite(result) or not minimum <= result <= maximum:
        raise ValueError("invalid number")
    return result


def positive_integer(value: Any) -> int:
    if type(value) is not int or value < 1:
        raise ValueError("invalid positive integer")
    return value


def enum_value(value: Any, allowed: frozenset[str]) -> str:
    result = string(value, nonempty=True)
    if result not in allowed:
        raise ValueError("invalid enum value")
    return result


def _check_json_value(value: Any) -> None:
    if value is None or type(value) in {str, bool, int}:
        return
    if type(value) is float:
        if not math.isfinite(value):
            raise ValueError("invalid extra parameter number")
        return
    if isinstance(value, list):
        for item in value:
            _check_json_value(item)
        return
    if isinstance(value, dict):
        for key, item in value.items():
            if not isinstance(key, str) or not key.strip() or key in UNSAFE_OBJECT_KEYS:
                raise ValueError("invalid extra parameter key")
            _check_json_value(item)
        return
    raise ValueError("invalid extra parameter value")


def extra_body(value: Any) -> dict[str, Any]:
    if not isinstance(value, dict):
        raise ValueError("invalid extra body")
    _check_json_value(value)
    if any(not key.strip() or key in RESERVED_EXTRA_BODY_KEYS for key in value):
        raise ValueError("reserved or blank extra parameter key")
    if len(json.dumps(value, ensure_ascii=False)) > MAX_EXTRA_BODY_CHARS:
        raise ValueError("extra body too large")
    return dict(value)


def is_loopback(hostname: str | None) -> bool:
    if hostname is None:
        return False
    if hostname == "localhost":
        return True
    try:
        return ipaddress.ip_address(hostname).is_loopback
    except ValueError:
        return False


def base_url(value: Any) -> str:
    raw = string(value)
    parsed = urlparse(raw)
    loopback = is_loopback(parsed.hostname)
    if (
        parsed.scheme not in {"http", "https"}
        or parsed.hostname is None
        or (parsed.scheme == "http" and not loopback)
        or parsed.username is not None
        or parsed.password is not None
        or parsed.query
        or parsed.fragment
    ):
        raise ValueError("unsafe provider base URL")
    _ = parsed.port
    return raw.rstrip("/")


def _read_provider(value: Mapping[str, Any]) -> dict[str, Any]:
    provider = value["provider"]
    if not isinstance(provider, dict):
        raise ValueError("invalid provider")
    provider_type = provider.get("type", "openai")
    if provider_type not in {"openai", "anthropic"}:
        raise ValueError("invalid provider type")
    provider["type"] = provider_type
    route = provider.get("route", ROUTE_AUTO)
    if route not in OPENAI_ROUTES:
        raise ValueError("invalid provider route")
    provider["route"] = route
    string(provider["modelId"], nonempty=True)
    provider["baseUrl"] = base_url(provider["baseUrl"])
    return provider


def _drop_null_optionals(value: dict[str, Any]) -> None:
    for key in OPTIONAL_INPUT_KEYS:
        if value.get(key) is None:
            value.pop(key, None)


def _read_optional_parameters(
    value: dict[str, Any],
    provider_type: str,
) -> None:
    _drop_null_optionals(value)
    if "temperature" in value:
        limit = 2
        if provider_type == "anthropic":
            limit = 1
        value["temperature"] = number(value["temperature"], 0, limit)
    if "topP" in value:
        value["topP"] = number(value["topP"], 0, 1)
    if "topK" in value:
        value["topK"] = positive_integer(value["topK"])
    if "reasoningEffort" in value:
        value["reasoningEffort"] = enum_value(value["reasoningEffort"], REASONING_EFFORTS)
    if "anthropicThinking" in value:
        value["anthropicThinking"] = enum_value(
            value["anthropicThinking"], ANTHROPIC_THINKING_MODES
        )
    if "thinkingBudgetTokens" in value:
        value["thinkingBudgetTokens"] = integer(value["thinkingBudgetTokens"], 1024, 1_000_000)
    if "extraBody" in value:
        value["extraBody"] = extra_body(value["extraBody"])


def read_request() -> Mapping[str, Any]:
    payload = sys.stdin.buffer.read(MAX_REQUEST_BYTES + 1)
    if len(payload) > MAX_REQUEST_BYTES:
        raise ValueError("request too large")
    value = json.loads(payload)
    if not isinstance(value, dict) or value.get("version") != 1:
        raise ValueError("invalid request")
    task = value.get("task", "generate")
    if task not in {"generate", "judge"}:
        raise ValueError("invalid task")
    value["task"] = task
    string(value["runId"], nonempty=True)
    string(value["system"], nonempty=True)
    string(value["prompt"], nonempty=True)
    integer(value["maxOutputTokens"], 256, 1_000_000)
    integer(value["timeoutMs"], 1_000, 900_000)
    provider = _read_provider(value)
    _read_optional_parameters(value, provider["type"])
    return value


def _sampling_parameters(request: Mapping[str, Any]) -> dict[str, Any]:
    parameters: dict[str, Any] = {"max_tokens": integer(request["maxOutputTokens"], 256, 1_000_000)}
    for request_key, parameter_key in (
        ("temperature", "temperature"),
        ("topP", "top_p"),
        ("topK", "top_k"),
    ):
        if request_key in request:
            parameters[parameter_key] = request[request_key]
    return parameters


def _merge_extra_body(parameters: dict[str, Any], extra: Mapping[str, Any]) -> dict[str, Any]:
    merged = dict(parameters)
    for key, value in extra.items():
        existing = merged.get(key)
        if key == "reasoning" and isinstance(existing, dict) and isinstance(value, Mapping):
            merged[key] = {**existing, **dict(value)}
        else:
            merged[key] = value
    return merged


def _anthropic_parameters(request: Mapping[str, Any]) -> dict[str, Any]:
    parameters = _sampling_parameters(request)
    mode = request.get("anthropicThinking", "default")
    if mode == "enabled":
        if "thinkingBudgetTokens" not in request:
            raise ValueError("missing thinking budget")
        budget = integer(request["thinkingBudgetTokens"], 1024, 1_000_000)
        if budget >= parameters["max_tokens"]:
            raise ValueError("thinking budget must be less than max output tokens")
        for key in SAMPLING_PARAMETER_KEYS:
            parameters.pop(key, None)
        parameters["thinking"] = {"type": "enabled", "budget_tokens": budget}
    elif mode == "disabled":
        parameters["thinking"] = {"type": "disabled"}
    return _merge_extra_body(parameters, request.get("extraBody") or {})


def _openai_parameters(request: Mapping[str, Any], *, route: str) -> dict[str, Any]:
    parameters = _sampling_parameters(request)
    effort = request.get("reasoningEffort")
    if effort is not None:
        if route == ROUTE_RESPONSES:
            parameters["reasoning"] = {"effort": effort}
        else:
            parameters["reasoning_effort"] = effort
        if effort != "none":
            for key in SAMPLING_PARAMETER_KEYS:
                parameters.pop(key, None)
    return _merge_extra_body(parameters, request.get("extraBody") or {})


def provider(request: Mapping[str, Any]) -> ModelProvider:
    api_key = os.environ.get("INKDRIFT_API_KEY", "").strip()
    if not api_key:
        raise ValueError("missing provider credential")
    config = request["provider"]
    timeout_seconds = integer(request["timeoutMs"], 1_000, 900_000) / 1000
    if config.get("type", "openai") == "anthropic":
        return AnthropicProvider(
            model_id=str(config["modelId"]),
            base_url=str(config["baseUrl"]),
            api_key=api_key,
            default_parameters=_anthropic_parameters(request),
            timeout_seconds=timeout_seconds,
        )
    route = config.get("route", ROUTE_AUTO)
    if route == ROUTE_RESPONSES:
        return OpenAIResponsesProvider(
            model_id=str(config["modelId"]),
            base_url=str(config["baseUrl"]),
            api_key=api_key,
            default_parameters=_openai_parameters(request, route=ROUTE_RESPONSES),
            timeout_seconds=timeout_seconds,
        )
    chat = OpenAIProvider(
        model_id=str(config["modelId"]),
        base_url=str(config["baseUrl"]),
        api_key=api_key,
        default_parameters=_openai_parameters(request, route=ROUTE_CHAT_COMPLETIONS),
        timeout_seconds=timeout_seconds,
    )
    if route == ROUTE_CHAT_COMPLETIONS:
        return chat
    return AutoOpenAIProvider(
        chat=chat,
        responses=OpenAIResponsesProvider(
            model_id=str(config["modelId"]),
            base_url=str(config["baseUrl"]),
            api_key=api_key,
            default_parameters=_openai_parameters(request, route=ROUTE_RESPONSES),
            timeout_seconds=timeout_seconds,
        ),
    )


def main() -> int:
    try:
        request = read_request()
        run = judge_svg if request["task"] == "judge" else generate_svg
        result = asyncio.run(run(request, provider(request)))
    except (KeyError, TypeError, ValueError, json.JSONDecodeError):
        result = {"kind": "failed", "code": "invalid-input", "message": "Invalid worker input"}
    except Exception as error:
        result = {
            "kind": "failed",
            "code": "provider-error",
            "message": provider_error_message(error)
            if isinstance(error, ProviderError)
            else GENERIC_PROVIDER_ERROR,
        }
    sys.stdout.write(json.dumps(result, ensure_ascii=False, separators=(",", ":")) + "\n")
    return 0 if result.get("kind") in {"succeeded", "judged"} else 1


if __name__ == "__main__":
    raise SystemExit(main())

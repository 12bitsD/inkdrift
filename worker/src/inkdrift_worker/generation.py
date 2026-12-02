import asyncio
import json
import re
from collections.abc import Mapping
from typing import Any

import httpx
from nextloop import (
    AgentLoop,
    CandidateRequest,
    FinishReason,
    InMemoryEventStore,
    LoopConfig,
    MemoryDeliveryOwner,
    ModelProvider,
    ModelResponse,
    ProviderError,
    ToolRegistry,
    TurnContext,
    TurnStatus,
)

from .judge import parse_judge_scores
from .svg import SvgError, sanitize_svg

GENERIC_PROVIDER_ERROR = "The model provider could not complete the request"
MAX_ERROR_MESSAGE_CHARS = 400
HTTP_ERROR_PATTERN = re.compile(r"^(?:OpenAI|Anthropic) HTTP (\d{3}):\s*(.*)$", re.DOTALL)
STREAM_ERROR_PATTERN = re.compile(r"^(?:OpenAI|Anthropic) stream error:\s*(.*)$", re.DOTALL)
SECRET_PATTERN = re.compile(r"(?i)(bearer\s+|(?:sk|key|token)-[a-z0-9_-]{6})[a-z0-9._-]+")


def error_detail(text: str) -> str:
    cleaned = text.strip()
    try:
        payload = json.loads(cleaned)
    except ValueError:
        return cleaned
    if isinstance(payload, dict):
        for key in ("error", "message", "detail"):
            value = payload.get(key)
            if isinstance(value, str) and value.strip():
                return value.strip()
            if isinstance(value, dict) and isinstance(value.get("message"), str):
                return value["message"].strip()
    return cleaned


def provider_error_message(error: ProviderError | None) -> str:
    if error is None:
        return GENERIC_PROVIDER_ERROR
    raw = str(error).strip()
    if not raw:
        return GENERIC_PROVIDER_ERROR
    http_match = HTTP_ERROR_PATTERN.match(raw)
    stream_match = STREAM_ERROR_PATTERN.match(raw)
    if http_match:
        status, body = http_match.groups()
        detail = error_detail(body)
        raw = f"Provider HTTP {status}: {detail}" if detail else f"Provider HTTP {status}"
    elif stream_match:
        raw = f"Provider stream error: {error_detail(stream_match.group(1))}"
    cleaned = SECRET_PATTERN.sub("[redacted]", " ".join(raw.split()))
    if len(cleaned) > MAX_ERROR_MESSAGE_CHARS:
        cleaned = cleaned[: MAX_ERROR_MESSAGE_CHARS - 1].rstrip() + "…"
    return cleaned or GENERIC_PROVIDER_ERROR


class ObservedProvider:
    def __init__(self, delegate: ModelProvider) -> None:
        self.delegate = delegate
        self.response: ModelResponse | None = None
        self.error: ProviderError | None = None

    async def complete(
        self, request: CandidateRequest, *, attempt: int, cancel: asyncio.Event
    ) -> ModelResponse:
        try:
            self.response = await self.delegate.complete(request, attempt=attempt, cancel=cancel)
        except ProviderError as error:
            self.error = error
            raise
        return self.response


def finish_reason(value: FinishReason | None) -> str | None:
    if value is None:
        return None
    return {
        FinishReason.STOP: "stop",
        FinishReason.TOOL_CALLS: "tool-calls",
        FinishReason.LENGTH: "length",
        FinishReason.CONTENT_FILTER: "content-filter",
        FinishReason.ERROR: "error",
        FinishReason.CANCELLED: "error",
    }[value]


def usage(response: ModelResponse | None) -> dict[str, int | None]:
    value = response.usage if response is not None else None
    return {
        "inputTokens": value.input_tokens if value is not None else None,
        "outputTokens": value.output_tokens if value is not None else None,
    }


async def run_single_turn(
    request: Mapping[str, Any], provider: ModelProvider
) -> tuple[dict[str, Any] | None, ModelResponse | None, str]:
    """Run one model call. Returns (failure, response, raw_text); failure is
    set only when the call itself did not produce a usable message."""
    observed = provider if isinstance(provider, ObservedProvider) else ObservedProvider(provider)
    delivery = MemoryDeliveryOwner()
    outcome = await AgentLoop().run(
        TurnContext(
            session_id=str(request["runId"]),
            input_id=f"{request['runId']}-input",
            initial_input=str(request["prompt"]),
            config=LoopConfig(
                system_prompt=str(request["system"]),
                context_window=2_000_000_000,
                output_reserve=0,
                max_protocol_corrections=0,
                max_provider_attempts=1,
                max_steps=1,
                max_model_calls=1,
                max_output_tokens=int(request["maxOutputTokens"]),
                turn_deadline_seconds=float(request["timeoutMs"]) / 1000,
            ),
            store=InMemoryEventStore(),
            provider=observed,
            tools=ToolRegistry(),
            delivery=delivery,
        )
    )
    response = observed.response
    if outcome.status != TurnStatus.SUCCEEDED or len(delivery.messages) != 1:
        provider_timed_out = observed.error is not None and isinstance(
            observed.error.__cause__, (TimeoutError, httpx.TimeoutException)
        )
        timed_out = outcome.error == "turn_deadline_exceeded" or provider_timed_out
        failure = {
            "kind": "failed",
            "code": "timeout" if timed_out else "provider-error",
            "message": "The model request timed out"
            if timed_out
            else provider_error_message(observed.error),
            "finishReason": response_finish_reason(response),
            "usage": usage(response),
        }
        return failure, response, ""
    return None, response, delivery.messages[0].content


def response_finish_reason(response: ModelResponse | None) -> str | None:
    reason = response.finish_reason if response is not None else None
    return finish_reason(reason)


async def judge_svg(
    request: Mapping[str, Any],
    provider: ModelProvider,
) -> dict[str, Any]:
    failure, response, raw_text = await run_single_turn(request, provider)
    if failure is not None:
        return failure
    if response is not None and response.finish_reason == FinishReason.LENGTH:
        return {
            "kind": "failed",
            "code": "invalid-json",
            "message": "The judge response was truncated",
            "rawText": raw_text,
            "finishReason": "length",
            "usage": usage(response),
        }
    try:
        verdict = parse_judge_scores(raw_text)
    except (ValueError, json.JSONDecodeError):
        return {
            "kind": "failed",
            "code": "invalid-json",
            "message": "The judge returned an unreadable score",
            "rawText": raw_text,
            "finishReason": response_finish_reason(response),
            "usage": usage(response),
        }
    return {
        "kind": "judged",
        "rawText": raw_text,
        "dimensions": {
            key: verdict[key]
            for key in (
                "composition",
                "expressiveness",
                "technicalQuality",
                "promptAdherence",
            )
        },
        "critique": verdict["critique"],
        "finishReason": response_finish_reason(response),
        "usage": usage(response),
    }


async def generate_svg(
    request: Mapping[str, Any],
    provider: ModelProvider,
) -> dict[str, Any]:
    failure, response, raw_text = await run_single_turn(request, provider)
    if failure is not None:
        return failure
    if response is not None and response.finish_reason == FinishReason.LENGTH:
        return {
            "kind": "failed",
            "code": "invalid-svg",
            "message": "The response was truncated before the SVG was complete",
            "rawText": raw_text,
            "finishReason": "length",
            "usage": usage(response),
        }
    try:
        svg = sanitize_svg(raw_text)
    except SvgError as error:
        return {
            "kind": "failed",
            "code": "invalid-svg",
            "message": str(error),
            "rawText": raw_text,
            "finishReason": response_finish_reason(response),
            "usage": usage(response),
        }
    return {
        "kind": "succeeded",
        "rawText": raw_text,
        "svg": svg,
        "finishReason": response_finish_reason(response),
        "usage": usage(response),
    }

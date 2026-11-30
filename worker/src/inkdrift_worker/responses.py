from __future__ import annotations

import asyncio
import json
from collections.abc import AsyncIterator, Mapping
from typing import Any

import httpx
from nextloop import (
    CandidateRequest,
    FinishReason,
    Message,
    ModelProvider,
    ModelResponse,
    ModelUsage,
    ProviderError,
)

ROUTE_AUTO = "auto"
ROUTE_CHAT_COMPLETIONS = "chat_completions"
ROUTE_RESPONSES = "responses"
OPENAI_ROUTES = (ROUTE_AUTO, ROUTE_CHAT_COMPLETIONS, ROUTE_RESPONSES)
ERROR_BODY_LIMIT_BYTES = 64 * 1024


def responses_endpoint(base_url: str) -> str:
    url = base_url.rstrip("/")
    if url.endswith("/chat/completions"):
        return url[: -len("/chat/completions")] + "/responses"
    if url.endswith("/responses"):
        return url
    return url + "/responses"


def is_unsupported_chat_route(error: ProviderError) -> bool:
    if error.partial_output:
        return False
    text = str(error).lower()
    if "chat_completions" not in text and "chat/completions" not in text:
        return False
    return (
        "does not support route" in text
        or "unsupported route" in text
        or "not supported" in text
        or "unknown route" in text
        or "no route" in text
        or error.code == "404"
    )


class AutoOpenAIProvider:
    def __init__(self, chat: ModelProvider, responses: ModelProvider) -> None:
        self.chat = chat
        self.responses = responses

    async def complete(
        self, request: CandidateRequest, *, attempt: int, cancel: asyncio.Event
    ) -> ModelResponse:
        try:
            return await self.chat.complete(request, attempt=attempt, cancel=cancel)
        except ProviderError as error:
            if cancel.is_set() or not is_unsupported_chat_route(error):
                raise
            return await self.responses.complete(request, attempt=attempt, cancel=cancel)


class OpenAIResponsesProvider:
    def __init__(
        self,
        *,
        model_id: str,
        base_url: str,
        api_key: str,
        default_parameters: Mapping[str, Any] | None = None,
        timeout_seconds: float = 60.0,
        http_client: httpx.AsyncClient | None = None,
    ) -> None:
        self.model_id = model_id
        self.endpoint = responses_endpoint(base_url)
        self.api_key = api_key
        self.default_parameters = dict(default_parameters or {})
        self.timeout_seconds = timeout_seconds
        self.http_client = http_client

    async def complete(
        self, request: CandidateRequest, *, attempt: int, cancel: asyncio.Event
    ) -> ModelResponse:
        if self.http_client is not None:
            return await self._stream(self.http_client, request, cancel)
        async with httpx.AsyncClient(timeout=self.timeout_seconds) as client:
            return await self._stream(client, request, cancel)

    def _body(self, request: CandidateRequest) -> dict[str, Any]:
        if request.tools:
            raise ProviderError("OpenAI Responses route does not support tools in Inkdrift")
        overrides = getattr(request, "parameters", None)
        merged = {
            **self.default_parameters,
            **(dict(overrides) if isinstance(overrides, Mapping) else {}),
        }
        parameters: dict[str, Any] = {}
        for key, value in merged.items():
            if value is None or key in {"messages", "input", "instructions", "stream", "top_k"}:
                continue
            parameters["max_output_tokens" if key == "max_tokens" else key] = value
        instructions, inputs = self._input(request.messages)
        body: dict[str, Any] = {
            "store": False,
            **parameters,
            "model": self.model_id,
            "input": inputs,
            "stream": True,
        }
        if instructions:
            body["instructions"] = instructions
        return body

    @staticmethod
    def _input(messages: tuple[Message, ...]) -> tuple[str, list[dict[str, Any]]]:
        system_parts: list[str] = []
        inputs: list[dict[str, Any]] = []
        for message in messages:
            if message.role in {"system", "developer"}:
                if message.content:
                    system_parts.append(message.content)
                continue
            content_type = "output_text" if message.role == "assistant" else "input_text"
            inputs.append(
                {
                    "role": message.role,
                    "content": [{"type": content_type, "text": message.content}],
                }
            )
        return "\n\n".join(system_parts), inputs

    async def _stream(
        self, client: httpx.AsyncClient, request: CandidateRequest, cancel: asyncio.Event
    ) -> ModelResponse:
        headers = {
            "Authorization": f"Bearer {self.api_key}",
            "Content-Type": "application/json",
            "Accept": "text/event-stream",
        }
        content_parts: list[str] = []
        refusal_parts: list[str] = []
        final_response: Mapping[str, Any] | None = None
        finish_reason: FinishReason | None = None
        usage: ModelUsage | None = None
        try:
            body = self._body(request)
            async with client.stream("POST", self.endpoint, json=body, headers=headers) as response:
                if response.status_code >= 400:
                    error_text = await _read_error_text(response)
                    raise ProviderError(
                        f"OpenAI HTTP {response.status_code}: {error_text}",
                        retryable=response.status_code in (408, 409, 429)
                        or response.status_code >= 500,
                        code=str(response.status_code),
                    )
                async for event_name, data in _data_events(response):
                    if cancel.is_set():
                        return ModelResponse(
                            content="".join(content_parts),
                            finish_reason=FinishReason.CANCELLED,
                        )
                    if data == "[DONE]":
                        break
                    payload = json.loads(data)
                    if not isinstance(payload, dict):
                        raise ProviderError(
                            "OpenAI stream error: invalid event payload",
                            partial_output=bool(content_parts),
                        )
                    kind = payload.get("type") or event_name
                    if kind == "error" or event_name == "error":
                        detail = payload.get("message") or data
                        raise ProviderError(
                            f"OpenAI stream error: {detail}",
                            partial_output=bool(content_parts or refusal_parts),
                        )
                    if kind == "response.output_text.delta":
                        delta = payload.get("delta")
                        if isinstance(delta, str) and delta:
                            content_parts.append(delta)
                    elif kind == "response.refusal.delta":
                        delta = payload.get("delta")
                        if isinstance(delta, str) and delta:
                            refusal_parts.append(delta)
                    elif kind in {"response.completed", "response.incomplete", "response.failed"}:
                        raw_response = payload.get("response")
                        final_response = (
                            raw_response if isinstance(raw_response, Mapping) else payload
                        )
                        usage = _usage(final_response.get("usage")) or usage
                        if kind == "response.failed":
                            raise ProviderError(
                                f"OpenAI stream error: {_failure_message(final_response)}",
                                partial_output=bool(content_parts or refusal_parts),
                            )
                        if kind == "response.completed" and final_response.get(
                            "status", "completed"
                        ) not in {None, "completed"}:
                            raise ProviderError(
                                f"OpenAI stream error: {_failure_message(final_response)}",
                                partial_output=bool(content_parts or refusal_parts),
                            )
                        finish_reason = (
                            FinishReason.STOP
                            if kind == "response.completed"
                            else _incomplete_reason(final_response)
                        )
                        break
            if finish_reason is None:
                raise ProviderError(
                    "OpenAI stream ended before response.completed",
                    retryable=True,
                    partial_output=bool(content_parts or refusal_parts),
                )
            if not content_parts and final_response is not None:
                content_parts.extend(_output_text(final_response))
            return ModelResponse(
                content="".join(content_parts),
                refusal="".join(refusal_parts) or None,
                finish_reason=finish_reason,
                usage=usage,
            )
        except ProviderError:
            raise
        except (TimeoutError, httpx.HTTPError, json.JSONDecodeError) as exc:
            raise ProviderError(
                f"OpenAI stream failed: {exc}",
                retryable=True,
                partial_output=bool(content_parts or refusal_parts),
            ) from exc


def _incomplete_reason(response: Mapping[str, Any]) -> FinishReason:
    details = response.get("incomplete_details")
    reason = details.get("reason") if isinstance(details, Mapping) else None
    if reason == "content_filter":
        return FinishReason.CONTENT_FILTER
    return FinishReason.LENGTH


def _failure_message(response: Mapping[str, Any]) -> str:
    error = response.get("error")
    if isinstance(error, Mapping) and isinstance(error.get("message"), str):
        return error["message"]
    details = response.get("incomplete_details")
    if isinstance(details, Mapping) and details.get("reason"):
        return f"response ended with status {response.get('status')}: {details['reason']}"
    return f"response ended with status {response.get('status', 'failed')}"


def _output_text(response: Mapping[str, Any]) -> list[str]:
    parts: list[str] = []
    output = response.get("output")
    if not isinstance(output, list):
        return parts
    for item in output:
        if not isinstance(item, Mapping):
            continue
        content = item.get("content")
        if not isinstance(content, list):
            continue
        for part in content:
            if not isinstance(part, Mapping):
                continue
            text = part.get("text")
            if part.get("type") in {None, "output_text"} and isinstance(text, str):
                parts.append(text)
    return parts


def _usage(value: Any) -> ModelUsage | None:
    if not isinstance(value, Mapping):
        return None
    details = value.get("input_tokens_details")
    cached = details.get("cached_tokens") if isinstance(details, Mapping) else None
    return ModelUsage(
        input_tokens=value.get("input_tokens"),
        output_tokens=value.get("output_tokens"),
        cached_input_tokens=cached,
    )


async def _data_events(response: httpx.Response) -> AsyncIterator[tuple[str, str]]:
    event = "message"
    data: list[str] = []
    async for line in response.aiter_lines():
        if not line:
            if data:
                yield event, "\n".join(data)
            event = "message"
            data = []
            continue
        if line.startswith(":"):
            continue
        if line.startswith("event:"):
            event = line[6:].strip()
        elif line.startswith("data:"):
            data.append(line[5:].lstrip())
    if data:
        yield event, "\n".join(data)


async def _read_error_text(response: httpx.Response) -> str:
    chunks: list[bytes] = []
    size = 0
    truncated = False
    try:
        async for chunk in response.aiter_bytes():
            remaining = ERROR_BODY_LIMIT_BYTES - size
            if len(chunk) > remaining:
                chunks.append(chunk[:remaining])
                truncated = True
                break
            chunks.append(chunk)
            size += len(chunk)
    except (TimeoutError, httpx.HTTPError) as exc:
        chunks.append(f"[error body read failed: {exc}]".encode())
    text = b"".join(chunks).decode("utf-8", errors="replace")
    return text + ("\n[truncated]" if truncated else "")

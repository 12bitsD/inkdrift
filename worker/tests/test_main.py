import io
import json
import unittest
from unittest import mock

from inkdrift_worker.main import MAX_REQUEST_BYTES, read_request
from inkdrift_worker.svg import sanitize_svg


def wrap(body: str) -> str:
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">{body}</svg>'


def request_payload(prompt: str) -> bytes:
    return json.dumps(
        {
            "version": 1,
            "task": "generate",
            "runId": "run-1",
            "system": "system",
            "prompt": prompt,
            "maxOutputTokens": 1024,
            "timeoutMs": 60000,
            "provider": {
                "type": "openai",
                "route": "auto",
                "modelId": "m",
                "baseUrl": "https://api.openai.com/v1",
            },
        }
    ).encode()


def read(payload: bytes):
    fake_stdin = mock.Mock()
    fake_stdin.buffer = io.BytesIO(payload)
    with mock.patch("sys.stdin", fake_stdin):
        return read_request()


class ReadRequestTest(unittest.TestCase):
    def test_accepts_prompt_embedding_max_size_svg(self):
        # A 4 MiB SVG plus JSON escaping must fit, or every second
        # episode round would fail with "request too large".
        payload = request_payload("a" * (4 * 1024 * 1024))
        self.assertLess(len(payload), MAX_REQUEST_BYTES)
        self.assertEqual(read(payload)["prompt"], "a" * (4 * 1024 * 1024))

    def test_accepts_real_sanitized_svg_with_json_escaping(self):
        # What a refine round actually sends: the sanitizer's own output
        # embedded in the prompt. Backslashes and quotes in the SVG text
        # expand ~2x under JSON escaping, and the request must still fit.
        text = '<text x="1" y="2">' + 'a\\b"c' * 800_000 + "</text>"
        svg = sanitize_svg(wrap(text))
        prompt = f"Original brief: b\n\n<previous-svg>\n{svg}\n</previous-svg>"
        payload = request_payload(prompt)
        self.assertGreater(len(payload), len(svg.encode("utf-8")))
        self.assertLess(len(payload), MAX_REQUEST_BYTES)
        self.assertEqual(read(payload)["prompt"], prompt)

    def test_rejects_oversized_request(self):
        payload = request_payload("a" * MAX_REQUEST_BYTES)
        with self.assertRaises(ValueError):
            read(payload)

    def test_treats_null_optional_parameters_as_omitted(self):
        raw = json.loads(request_payload("draw"))
        optional_keys = (
            "temperature",
            "topP",
            "topK",
            "reasoningEffort",
            "anthropicThinking",
            "thinkingBudgetTokens",
            "extraBody",
        )
        raw.update(dict.fromkeys(optional_keys))
        parsed = read(json.dumps(raw).encode())
        for key in optional_keys:
            self.assertNotIn(key, parsed)


if __name__ == "__main__":
    unittest.main()

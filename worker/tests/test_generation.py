import asyncio
import unittest

from nextloop import FinishReason, ModelResponse, ModelUsage, ProviderError

from inkdrift_worker.generation import generate_svg, judge_svg

SVG_TEXT = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="5" height="5"/></svg>'
)
JUDGE_TEXT = (
    '{"composition": 7, "expressiveness": 8, "technicalQuality": 6,'
    ' "promptAdherence": 9, "critique": "Solid."}'
)


class FakeProvider:
    """Scripted ModelProvider: pops one canned response per call."""

    def __init__(self, replies):
        self.replies = list(replies)
        self.requests = []

    async def complete(self, request, *, attempt, cancel):
        self.requests.append(request)
        reply = self.replies.pop(0)
        if isinstance(reply, Exception):
            raise reply
        return reply


def ok(content):
    return ModelResponse(
        content=content,
        finish_reason=FinishReason.STOP,
        usage=ModelUsage(input_tokens=10, output_tokens=20),
    )


def request(prompt="draw a bike", task="generate"):
    return {
        "runId": "run-1",
        "task": task,
        "system": "sys",
        "prompt": prompt,
        "maxOutputTokens": 1000,
        "timeoutMs": 30_000,
    }


class GenerateSvgTest(unittest.TestCase):
    def test_success_returns_sanitized_svg(self):
        provider = FakeProvider([ok(f"prefix {SVG_TEXT} suffix")])
        result = asyncio.run(generate_svg(request(), provider))
        self.assertEqual(result["kind"], "succeeded")
        self.assertIn("<rect", result["svg"])
        self.assertNotIn("prefix", result["svg"])
        expected_usage = {
            "inputTokens": 10,
            "outputTokens": 20,
        }
        self.assertEqual(result["usage"], expected_usage)
        self.assertEqual(len(provider.requests), 1)

    def test_three_rounds_are_three_real_calls(self):
        provider = FakeProvider([ok(SVG_TEXT), ok(SVG_TEXT), ok(SVG_TEXT)])
        for _ in range(3):
            result = asyncio.run(generate_svg(request(), provider))
            self.assertEqual(result["kind"], "succeeded")
        self.assertEqual(len(provider.requests), 3)

    def test_provider_error_maps_to_provider_error(self):
        provider = FakeProvider([ProviderError("OpenAI HTTP 500: boom")])
        result = asyncio.run(generate_svg(request(), provider))
        self.assertEqual(result["kind"], "failed")
        self.assertEqual(result["code"], "provider-error")

    def test_invalid_svg_fails_without_svg(self):
        provider = FakeProvider([ok("no svg here")])
        result = asyncio.run(generate_svg(request(), provider))
        self.assertEqual(result["kind"], "failed")
        self.assertEqual(result["code"], "invalid-svg")
        self.assertEqual(result["rawText"], "no svg here")


class JudgeSvgTest(unittest.TestCase):
    def test_valid_scores_return_judged_with_normalized_verdict(self):
        provider = FakeProvider([ok(JUDGE_TEXT)])
        result = asyncio.run(judge_svg(request(task="judge"), provider))
        self.assertEqual(result["kind"], "judged")
        self.assertEqual(result["dimensions"]["composition"], 7)
        self.assertEqual(result["dimensions"]["promptAdherence"], 9)
        self.assertEqual(result["critique"], "Solid.")
        self.assertEqual(len(provider.requests), 1)

    def test_bad_json_fails_instead_of_defaulting_scores(self):
        provider = FakeProvider([ok("surely not json")])
        result = asyncio.run(judge_svg(request(task="judge"), provider))
        self.assertEqual(result["kind"], "failed")
        self.assertEqual(result["code"], "invalid-json")
        self.assertNotIn("dimensions", result)
        self.assertEqual(result["rawText"], "surely not json")


if __name__ == "__main__":
    unittest.main()

import json
import unittest

from inkdrift_worker.judge import parse_judge_scores


def payload(**overrides):
    body = {
        "score": 6.5,
        "critique": "Flat lighting and stiff pose; wheels lack perspective.",
    }
    body.update(overrides)
    return json.dumps(body)


GOOD = payload()


class ParseJudgeScoresTest(unittest.TestCase):
    def test_parses_single_overall_score(self):
        result = parse_judge_scores(GOOD)
        self.assertEqual(result["score"], 6.5)
        self.assertIn("stiff pose", result["critique"])

    def test_accepts_integer_score(self):
        self.assertEqual(parse_judge_scores(payload(score=5))["score"], 5.0)

    def test_tolerates_fenced_json(self):
        result = parse_judge_scores(f"Verdict:\n```json\n{GOOD}\n```")
        self.assertEqual(result["score"], 6.5)

    def test_rejects_broken_json(self):
        with self.assertRaises(ValueError):
            parse_judge_scores("not json at all")

    def test_rejects_missing_score(self):
        with self.assertRaises(ValueError):
            parse_judge_scores(json.dumps({"critique": "x"}))

    def test_rejects_out_of_range_or_non_numeric_score(self):
        for bad in (10.5, -0.5, "8", True, float("nan")):
            with self.assertRaises(ValueError):
                parse_judge_scores(payload(score=bad))

    def test_rejects_missing_critique(self):
        with self.assertRaises(ValueError):
            parse_judge_scores(payload(critique="  "))


if __name__ == "__main__":
    unittest.main()

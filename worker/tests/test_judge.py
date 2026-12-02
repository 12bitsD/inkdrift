import json
import unittest

from inkdrift_worker.judge import parse_judge_scores


def good_dims() -> dict:
    return {
        "composition": 7,
        "expressiveness": 8,
        "technicalQuality": 6,
        "promptAdherence": 9,
    }


def payload(**overrides):
    body = {
        **good_dims(),
        "critique": "Strong silhouette; flatten the gradient banding.",
    }
    body.update(overrides)
    return json.dumps(body)


GOOD = payload()


class ParseJudgeScoresTest(unittest.TestCase):
    def test_parses_valid_json(self):
        result = parse_judge_scores(GOOD)
        self.assertEqual(result["composition"], 7)
        self.assertEqual(result["promptAdherence"], 9)
        self.assertIn("silhouette", result["critique"])

    def test_tolerates_fenced_json(self):
        result = parse_judge_scores(f"Here is the score:\n```json\n{GOOD}\n```")
        self.assertEqual(result["expressiveness"], 8)

    def test_rejects_broken_json(self):
        with self.assertRaises(ValueError):
            parse_judge_scores("not json at all")

    def test_rejects_missing_dimension(self):
        broken = good_dims()
        del broken["promptAdherence"]
        with self.assertRaises(ValueError):
            parse_judge_scores(json.dumps({**broken, "critique": "x"}))

    def test_rejects_out_of_range_and_non_integer(self):
        with self.assertRaises(ValueError):
            parse_judge_scores(payload(composition=11))
        with self.assertRaises(ValueError):
            parse_judge_scores(payload(composition=7.5))

    def test_rejects_missing_critique(self):
        with self.assertRaises(ValueError):
            parse_judge_scores(payload(critique="  "))


if __name__ == "__main__":
    unittest.main()

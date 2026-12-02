import json
import re
from typing import Any

DIMENSION_KEYS = (
    "composition",
    "expressiveness",
    "technicalQuality",
    "promptAdherence",
)
JSON_BLOCK_PATTERN = re.compile(r"```(?:json)?\s*([\s\S]*?)```")


def _extract_json(raw_text: str) -> str:
    cleaned = raw_text.strip()
    fenced = JSON_BLOCK_PATTERN.search(cleaned)
    if fenced is not None:
        cleaned = fenced.group(1).strip()
    # Tolerate leading/trailing prose around the JSON object, but nothing else.
    start = cleaned.find("{")
    end = cleaned.rfind("}")
    if start == -1 or end <= start:
        raise ValueError("no JSON object found")
    return cleaned[start : end + 1]


def parse_judge_scores(raw_text: str) -> dict[str, Any]:
    value = json.loads(_extract_json(raw_text))
    if not isinstance(value, dict):
        raise ValueError("judge response is not an object")
    dimensions: dict[str, int] = {}
    for key in DIMENSION_KEYS:
        score = value.get(key)
        if type(score) is not int or not 0 <= score <= 10:
            raise ValueError(f"invalid judge score for {key}")
        dimensions[key] = score
    critique = value.get("critique")
    if not isinstance(critique, str) or not critique.strip():
        raise ValueError("missing critique")
    return {**dimensions, "critique": critique.strip()}

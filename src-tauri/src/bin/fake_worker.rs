// Test-only stand-in for the Python worker: reads one JSON request from
// stdin and answers with a valid worker response, so end-to-end tests can
// exercise the full command → runner → worker → store path without any
// network or paid provider. Built as a bin target; integration tests point
// WorkerSpec::Override at it via CARGO_BIN_EXE_fake-worker.

use std::io::Read;

fn main() {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    let request: serde_json::Value = serde_json::from_str(&input).unwrap();
    let task = request.get("task").and_then(|t| t.as_str()).unwrap_or("");
    let response = if task == "judge" {
        serde_json::json!({
            "kind": "judged",
            "rawText": "{\"composition\":8,\"expressiveness\":7,\"technicalQuality\":9,\"promptAdherence\":6,\"critique\":\"solid work\"}",
            "dimensions": {
                "composition": 8,
                "expressiveness": 7,
                "technicalQuality": 9,
                "promptAdherence": 6
            },
            "critique": "solid work",
            "finishReason": "stop",
            "usage": {"inputTokens": 5, "outputTokens": 7}
        })
    } else {
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"10\" height=\"10\"/></svg>";
        serde_json::json!({
            "kind": "succeeded",
            "rawText": svg,
            "svg": svg,
            "finishReason": "stop",
            "usage": {"inputTokens": 5, "outputTokens": 7}
        })
    };
    println!("{response}");
}

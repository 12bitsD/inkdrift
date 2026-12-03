use crate::models::JudgeScore;
use crate::runner::{ActiveRun, WorkerSpec};
use crate::store::{now_iso, Store};
use crate::worker::execute;
use std::sync::Arc;
use uuid::Uuid;

// Judge calls: prompt assembly, score parsing, and persistence through the
// caller. A cancelled judge persists nothing.

const JUDGE_PROMPT_VERSION: &str = "judge-v2-strict";
pub(crate) fn run_judge(
    spec: &WorkerSpec,
    store: &Store,
    run_id: &Uuid,
    judge_profile_id: &Uuid,
    active: &Arc<ActiveRun>,
) -> Result<JudgeScore, String> {
    let run = store.get_run(run_id).map_err(|e| e.to_string())?;
    let (profile, api_key) = store
        .credentials(judge_profile_id)
        .map_err(|e| e.to_string())?;
    let subject = run.svg.clone().unwrap_or_else(|| run.raw_response.clone());
    let prompt = format!(
        "Brief: {}\n\n<candidate>\n{subject}\n</candidate>",
        run.meta.prompt
    );
    let score_id = Uuid::new_v4();
    let self_judge = run.meta.profile_id == *judge_profile_id;
    let created_at = now_iso();
    let base = JudgeScore {
        id: score_id,
        run_id: *run_id,
        judge_profile_id: profile.id,
        judge_profile_name: profile.name.clone(),
        judge_model_id: profile.model_id.clone(),
        self_judge,
        status: "failed".to_owned(),
        dimensions: None,
        overall: None,
        critique: None,
        raw_response: String::new(),
        error_message: None,
        judge_prompt_version: JUDGE_PROMPT_VERSION.to_owned(),
        created_at: created_at.clone(),
    };
    let outcome = execute(
        spec, &profile, &api_key, &score_id, &prompt, "judge", active,
    );
    let score = match outcome {
        Ok(success) => {
            match success.judged.or_else(|| parse_judged(&success.raw_text)) {
                Some((score, critique)) => JudgeScore {
                    status: "succeeded".to_owned(),
                    overall: Some(score),
                    dimensions: None,
                    critique: Some(critique),
                    raw_response: success.raw_text,
                    ..base
                },
                None => JudgeScore {
                    error_message: Some(
                        "The judge returned an unreadable score".to_owned(),
                    ),
                    raw_response: success.raw_text,
                    ..base
                },
            }
        }
        Err(failure) => {
            // A cancelled judge produced nothing; persisting it would leave
            // a garbage "failed" score on the run.
            if failure.code == "cancelled" {
                return Err("The judge call was cancelled".to_owned());
            }
            JudgeScore {
                error_message: Some(failure.message),
                raw_response: failure.raw_text,
                ..base
            }
        }
    };
    store.add_judge_score(&score).map_err(|e| e.to_string())?;
    Ok(score)
}

// The worker already validated the judge JSON; this re-check is the IPC
// boundary and mirrors the strict single-score schema.
fn parse_judged(raw: &str) -> Option<(f64, String)> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let score = match value.get("score") {
        Some(raw_score) => judge_number(raw_score)?,
        None => legacy_dimension_mean(&value)?,
    };
    let critique = value.get("critique")?.as_str()?.trim();
    if critique.is_empty() {
        return None;
    }
    Some((score, critique.to_owned()))
}

fn judge_number(raw: &serde_json::Value) -> Option<f64> {
    let score = raw.as_f64()?;
    (score.is_finite() && (0.0..=10.0).contains(&score)).then_some(score)
}

fn legacy_dimension_mean(value: &serde_json::Value) -> Option<f64> {
    let sum: f64 = [
        "composition",
        "expressiveness",
        "technicalQuality",
        "promptAdherence",
    ]
    .iter()
    .map(|key| judge_number(value.get(key)?))
    .collect::<Option<Vec<_>>>()?
    .into_iter()
    .sum();
    Some(((sum / 4.0) * 10.0).round() / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn judge_prompt_is_strict_single_score_v2() {
        assert_eq!(JUDGE_PROMPT_VERSION, "judge-v2-strict");
        let prompt = crate::worker::JUDGE_SYSTEM_PROMPT;
        assert!(prompt.contains("\"score\""));
        assert!(prompt.contains("3.0"));
        assert!(prompt.contains("6.5"));
        assert!(prompt.contains("9.0"));
    }
    #[cfg(unix)]
    #[test]
    fn cancelled_judge_persists_no_score() {
        use crate::credentials::FakeBackend;
        use crate::store::Store;
        use crate::validate::ProfileInput;
        use crate::worker::testutil::record;
        let dir = tempfile::TempDir::new().unwrap();
        let store = Store::new(
            dir.path().to_path_buf(),
            Arc::new(FakeBackend::default()),
        );
        store.initialize().unwrap();
        let profile_id = Uuid::new_v4();
        store
            .save_profile(&ProfileInput {
                id: profile_id,
                name: "P".to_owned(),
                provider_type: "openai".to_owned(),
                base_url: "http://localhost:1".to_owned(),
                api_route: None,
                model_id: "m".to_owned(),
                timeout_ms: 60_000,
                max_output_tokens: 100,
                temperature: None,
                top_p: None,
                top_k: None,
                reasoning_effort: None,
                anthropic_thinking: None,
                thinking_budget_tokens: None,
                extra_body: None,
                api_key: Some("key".to_owned()),
                fork_from_id: None,
            })
            .unwrap();
        let run = record(Uuid::new_v4(), "succeeded");
        store.save_run(&run).unwrap();
        let active = Arc::new(ActiveRun::new());
        active.cancel();
        let spec = WorkerSpec::Override {
            program: "/bin/true".to_owned(),
        };
        let result =
            run_judge(&spec, &store, &run.meta.id, &profile_id, &active);
        assert!(result.is_err());
        assert!(store.get_scores(&run.meta.id).unwrap().is_empty());
    }
    #[test]
    fn judged_payload_must_be_strict() {
        let raw = r#"{"score":6.5,"critique":"stiff pose"}"#;
        let (score, critique) = parse_judged(raw).unwrap();
        assert!((score - 6.5).abs() < f64::EPSILON);
        assert_eq!(critique, "stiff pose");
        assert!(parse_judged(r#"{"score":10.5,"critique":"x"}"#).is_none());
        assert!(parse_judged(r#"{"score":-1,"critique":"x"}"#).is_none());
        assert!(parse_judged(r#"{"score":6.5}"#).is_none());
    }
}

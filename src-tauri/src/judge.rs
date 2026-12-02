use crate::models::{JudgeDimensions, JudgeScore};
use crate::runner::{ActiveRun, WorkerSpec};
use crate::store::{now_iso, Store};
use crate::worker::execute;
use std::sync::Arc;
use uuid::Uuid;

// Judge calls: prompt assembly, score parsing, and persistence through the
// caller. A cancelled judge persists nothing.

const JUDGE_PROMPT_VERSION: &str = "judge-v1";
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
                Some((dimensions, critique)) => JudgeScore {
                    status: "succeeded".to_owned(),
                    overall: Some(overall_score(&dimensions)),
                    dimensions: Some(dimensions),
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
// boundary and mirrors the strict schema.
fn parse_judged(raw: &str) -> Option<(JudgeDimensions, String)> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let dimensions = JudgeDimensions {
        composition: judge_int(&value, "composition")?,
        expressiveness: judge_int(&value, "expressiveness")?,
        technical_quality: judge_int(&value, "technicalQuality")?,
        prompt_adherence: judge_int(&value, "promptAdherence")?,
    };
    let critique = value.get("critique")?.as_str()?.trim();
    if critique.is_empty() {
        return None;
    }
    Some((dimensions, critique.to_owned()))
}

fn judge_int(value: &serde_json::Value, key: &str) -> Option<i32> {
    let score = value.get(key)?.as_i64()?;
    if (0..=10).contains(&score) {
        Some(score as i32)
    } else {
        None
    }
}

fn overall_score(dimensions: &JudgeDimensions) -> f64 {
    let sum = dimensions.composition
        + dimensions.expressiveness
        + dimensions.technical_quality
        + dimensions.prompt_adherence;
    ((sum as f64 / 4.0) * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overall_score_is_dimension_mean() {
        let dimensions = JudgeDimensions {
            composition: 8,
            expressiveness: 7,
            technical_quality: 9,
            prompt_adherence: 6,
        };
        assert!((overall_score(&dimensions) - 7.5).abs() < f64::EPSILON);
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
        let raw = r#"{"composition":8,"expressiveness":7,"technicalQuality":9,"promptAdherence":6,"critique":"ok"}"#;
        let (dimensions, critique) = parse_judged(raw).unwrap();
        assert_eq!(dimensions.composition, 8);
        assert_eq!(critique, "ok");
        assert!(parse_judged(r#"{"composition":11,"expressiveness":7,"technicalQuality":9,"promptAdherence":6,"critique":"x"}"#).is_none());
        assert!(parse_judged(r#"{"composition":8}"#).is_none());
    }
}

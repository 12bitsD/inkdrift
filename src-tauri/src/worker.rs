use crate::models::{ModelProfile, RunMetadata, RunRecord, TokenUsage};
use crate::runner::{ActiveRun, WorkerSpec};
use crate::store::{now_iso, prompt_hash};
use serde::Deserialize;
use serde_json::json;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

// One-shot Python worker processes: payload build, spawn, cancel/timeout
// kill, and stdout parsing. Nothing here persists; callers decide what to
// save.

// Runs the Python worker as a one-shot process per call. Cancellation and
// timeouts kill the real process; stdout is capped at MAX_WORKER_OUTPUT.
// The response carries the SVG twice (rawText + sanitized svg, each up to
// the worker's 4 MiB SVG limit) and JSON escaping can double every byte,
// so 2 * 4 MiB * 2 = 16 MiB plus envelope overhead needs headroom.

const MAX_WORKER_OUTPUT: usize = 20 * 1024 * 1024;
const SYSTEM_PROMPT: &str = "You are an SVG generator. Return only one self-contained SVG document. Do not include Markdown, explanations, or any other text.";
pub(crate) const JUDGE_SYSTEM_PROMPT: &str = "You are an uncompromising senior art director and SVG engineer judging one SVG against its brief. Be strict and skeptical: most model-generated SVGs are mediocre and belong between 3.0 and 6.5. Never give high marks merely for including the requested objects or looking tidy at first glance. Calibrated scale (0.0-10.0, one decimal place): 0.0-2.9 = broken, incomplete, off-brief, or incoherent; 3.0-4.9 = crude or amateurish, obvious anatomy/perspective/proportion errors, basic default shapes, or missing brief details; 5.0-6.4 = competent but generic, readable subject with noticeable flaws in composition, depth, or polish; 6.5-7.9 = genuinely good, solid composition, appealing palette, clean geometry, only minor defects; 8.0-8.9 = excellent portfolio-grade work with strong visual hierarchy and refined detail; 9.0-10.0 = exceptional masterpiece with zero noticeable defects, almost never award 9.0 or above. Rules: (1) Inspect geometry, layering, perspective, and (if animated) mechanical alignment and loop smoothness; deduct 1-3 points for every concrete defect. (2) Never award 8.0+ to work built from basic primitives without deliberate composition and expressive detail. (3) List concrete defects first in the critique, then assign one overall score. Reply with only a JSON object, no Markdown fences, in exactly this shape: {\"score\": <0.0-10.0 number>, \"critique\": \"<2-4 sentences of concrete, strict critique>\"}";
#[derive(Debug, Clone)]
pub struct WorkerFailure {
    pub code: String,
    pub message: String,
    pub raw_text: String,
}

pub type RunOutcome = std::result::Result<WorkerSuccess, WorkerFailure>;

#[derive(Debug)]
pub struct WorkerSuccess {
    pub raw_text: String,
    pub svg: Option<String>,
    pub finish_reason: Option<String>,
    pub usage: TokenUsage,
    pub judged: Option<(f64, String)>,
}
// One round = one real model call. Nothing is persisted here; the caller
// decides what to save.
pub(crate) fn run_once(
    spec: &WorkerSpec,
    profile: &ModelProfile,
    api_key: &str,
    prompt: &str,
    episode_id: Option<Uuid>,
    round_index: Option<u32>,
    active: &Arc<ActiveRun>,
) -> Result<RunRecord, String> {
    let started = Instant::now();
    let run_id = Uuid::new_v4();
    let mut meta = RunMetadata {
        id: run_id,
        profile_id: profile.id,
        profile_name: profile.name.clone(),
        model_id: profile.model_id.clone(),
        prompt: prompt.to_owned(),
        prompt_hash: prompt_hash(prompt),
        created_at: now_iso(),
        duration_ms: 0,
        status: "failed".to_owned(),
        error_code: None,
        error_message: None,
        finish_reason: None,
        usage: TokenUsage {
            input_tokens: None,
            output_tokens: None,
        },
        has_svg: false,
        episode_id,
        round_index,
    };
    if active.is_cancelled() {
        meta.status = "cancelled".to_owned();
        meta.error_code = Some("cancelled".to_owned());
        meta.error_message = Some("Generation cancelled".to_owned());
        meta.duration_ms = started.elapsed().as_millis() as u64;
        return Ok(RunRecord {
            meta,
            raw_response: String::new(),
            svg: None,
        });
    }
    let outcome =
        execute(spec, profile, api_key, &run_id, prompt, "generate", active);
    let record = match outcome {
        Ok(success) => RunRecord {
            meta: RunMetadata {
                status: "succeeded".to_owned(),
                finish_reason: success.finish_reason,
                usage: success.usage,
                has_svg: true,
                ..meta
            },
            raw_response: success.raw_text,
            svg: success.svg,
        },
        Err(failure) => RunRecord {
            meta: RunMetadata {
                status: if failure.code == "cancelled" {
                    "cancelled".to_owned()
                } else {
                    "failed".to_owned()
                },
                error_code: Some(failure.code),
                error_message: Some(failure.message),
                finish_reason: None,
                usage: TokenUsage {
                    input_tokens: None,
                    output_tokens: None,
                },
                has_svg: false,
                ..meta
            },
            raw_response: failure.raw_text,
            svg: None,
        },
    };
    let mut record = record;
    record.meta.duration_ms = started.elapsed().as_millis() as u64;
    Ok(record)
}

pub(crate) fn execute(
    spec: &WorkerSpec,
    profile: &ModelProfile,
    api_key: &str,
    run_id: &Uuid,
    prompt: &str,
    task: &str,
    active: &Arc<ActiveRun>,
) -> RunOutcome {
    if active.is_cancelled() {
        return Err(cancelled_failure());
    }
    let payload = worker_payload(profile, run_id, prompt, task);
    let response = spawn_worker(spec, profile, api_key, payload, active)?;
    if active.is_cancelled() {
        return Err(cancelled_failure());
    }
    parse_worker_response(&response.stdout)
}

fn cancelled_failure() -> WorkerFailure {
    WorkerFailure {
        code: "cancelled".to_owned(),
        message: "Generation cancelled".to_owned(),
        raw_text: String::new(),
    }
}

fn worker_payload(
    profile: &ModelProfile,
    run_id: &Uuid,
    prompt: &str,
    task: &str,
) -> serde_json::Value {
    let system = if task == "judge" {
        JUDGE_SYSTEM_PROMPT
    } else {
        SYSTEM_PROMPT
    };
    let route = profile
        .api_route
        .clone()
        .unwrap_or_else(|| "auto".to_owned());
    let mut payload = json!({
        "version": 1,
        "task": task,
        "runId": run_id,
        "system": system,
        "prompt": prompt,
        "provider": {
            "type": profile.provider_type,
            "route": route,
            "modelId": profile.model_id,
            "baseUrl": profile.base_url,
        },
        "maxOutputTokens": profile.max_output_tokens,
        "timeoutMs": profile.timeout_ms,
    });
    let object = payload.as_object_mut().expect("object payload");
    let optional = [
        (
            "temperature",
            profile.temperature.map(serde_json::Value::from),
        ),
        ("topP", profile.top_p.map(serde_json::Value::from)),
        ("topK", profile.top_k.map(serde_json::Value::from)),
        (
            "reasoningEffort",
            profile
                .reasoning_effort
                .clone()
                .map(serde_json::Value::from),
        ),
        (
            "anthropicThinking",
            profile
                .anthropic_thinking
                .clone()
                .map(serde_json::Value::from),
        ),
        (
            "thinkingBudgetTokens",
            profile.thinking_budget_tokens.map(serde_json::Value::from),
        ),
        (
            "extraBody",
            profile.extra_body.clone().map(serde_json::Value::from),
        ),
    ];
    for (key, value) in optional {
        if let Some(value) = value {
            object.insert(key.to_owned(), value);
        }
    }
    payload
}

#[derive(Debug)]
pub struct WorkerSpawnResult {
    pub stdout: String,
}

fn spawn_worker(
    spec: &WorkerSpec,
    profile: &ModelProfile,
    api_key: &str,
    payload: serde_json::Value,
    active: &Arc<ActiveRun>,
) -> Result<WorkerSpawnResult, WorkerFailure> {
    let (mut command, python_path) = worker_command(spec);
    command.env_clear();
    // Minimal environment: PATH plus the variables Windows needs to start a
    // process at all. The API key only ever travels in INKDRIFT_API_KEY.
    command.env("PATH", std::env::var("PATH").unwrap_or_default());
    for name in ["SystemRoot", "TEMP", "TMP"] {
        if let Ok(value) = std::env::var(name) {
            command.env(name, value);
        }
    }
    command.env("PYTHONUNBUFFERED", "1");
    command.env("INKDRIFT_API_KEY", api_key);
    if let Some(path) = python_path {
        command.env("PYTHONPATH", path);
    }
    command.stdin(Stdio::piped());
    command.stdout(Stdio::piped());
    command.stderr(Stdio::null());
    let mut child = command.spawn().map_err(|_| WorkerFailure {
        code: "worker-error".to_owned(),
        message: "The Nextloop worker could not be started".to_owned(),
        raw_text: String::new(),
    })?;
    let mut stdin = child.stdin.take().unwrap();
    let body = payload.to_string();
    std::thread::spawn(move || {
        let _ = stdin.write_all(body.as_bytes());
    });
    let mut stdout = child.stdout.take().unwrap();
    let reader_active = Arc::clone(active);
    let reader = std::thread::spawn(move || {
        let mut buffer = Vec::new();
        let mut chunk = [0_u8; 8192];
        loop {
            match stdout.read(&mut chunk) {
                Ok(0) => break,
                Ok(size) => {
                    buffer.extend_from_slice(&chunk[..size]);
                    if buffer.len() > MAX_WORKER_OUTPUT {
                        // Stop the worker instead of waiting for a timeout.
                        kill_worker(&reader_active);
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        buffer
    });
    *active.child.lock().unwrap() = Some(child);
    // Close the register-then-check race: a cancel that landed while the
    // process was starting must still kill it.
    if active.is_cancelled() {
        kill_worker(active);
    }
    let deadline =
        Instant::now() + Duration::from_millis(profile.timeout_ms + 2_000);
    let outcome = wait_for_worker(active, deadline);
    let buffer = reader.join().unwrap_or_default();
    match outcome {
        WaitOutcome::Cancelled => Err(cancelled_failure()),
        WaitOutcome::TimedOut => Err(WorkerFailure {
            code: "timeout".to_owned(),
            message: "The generation timed out".to_owned(),
            raw_text: String::new(),
        }),
        WaitOutcome::Done if buffer.len() > MAX_WORKER_OUTPUT => {
            Err(WorkerFailure {
                code: "worker-error".to_owned(),
                message: "The worker response exceeded the 20 MB limit"
                    .to_owned(),
                raw_text: String::new(),
            })
        }
        WaitOutcome::Done => Ok(WorkerSpawnResult {
            stdout: String::from_utf8_lossy(&buffer).into_owned(),
        }),
    }
}

enum WaitOutcome {
    Done,
    Cancelled,
    TimedOut,
}

fn worker_exited(active: &ActiveRun) -> bool {
    let mut guard = active.child.lock().unwrap();
    match guard.as_mut() {
        Some(child) => child.try_wait().ok().flatten().is_some(),
        None => true,
    }
}

fn kill_worker(active: &ActiveRun) {
    if let Ok(mut guard) = active.child.lock() {
        if let Some(child) = guard.as_mut() {
            let _ = child.kill();
        }
    }
}

fn wait_for_worker(active: &ActiveRun, deadline: Instant) -> WaitOutcome {
    loop {
        if active.is_cancelled() {
            return WaitOutcome::Cancelled;
        }
        if worker_exited(active) {
            return WaitOutcome::Done;
        }
        if Instant::now() > deadline {
            kill_worker(active);
            return WaitOutcome::TimedOut;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn worker_command(spec: &WorkerSpec) -> (Command, Option<String>) {
    match spec {
        WorkerSpec::Override { program } => (Command::new(program), None),
        WorkerSpec::DevPython { python, pythonpath } => {
            let mut command = Command::new(python);
            command.args(["-m", "inkdrift_worker"]);
            (command, Some(pythonpath.clone()))
        }
        WorkerSpec::Packaged { dir } => {
            let executable = if cfg!(target_os = "windows") {
                "inkdrift-worker.exe"
            } else {
                "inkdrift-worker"
            };
            (Command::new(dir.join(executable)), None)
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkerUsage {
    #[serde(default)]
    input_tokens: Option<i64>,
    #[serde(default)]
    output_tokens: Option<i64>,
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
enum WorkerResponse {
    Succeeded {
        raw_text: String,
        svg: String,
        finish_reason: Option<String>,
        usage: WorkerUsage,
    },
    Judged {
        raw_text: String,
        score: f64,
        critique: String,
        finish_reason: Option<String>,
        usage: WorkerUsage,
    },
    Failed {
        code: String,
        message: String,
        #[serde(default)]
        raw_text: Option<String>,
    },
}

fn parse_worker_response(stdout: &str) -> RunOutcome {
    let parsed: std::result::Result<WorkerResponse, _> =
        serde_json::from_str(stdout);
    match parsed {
        Ok(WorkerResponse::Succeeded {
            raw_text,
            svg,
            finish_reason,
            usage,
        }) => Ok(WorkerSuccess {
            raw_text,
            svg: Some(svg),
            finish_reason,
            usage: TokenUsage {
                input_tokens: usage.input_tokens,
                output_tokens: usage.output_tokens,
            },
            judged: None,
        }),
        Ok(WorkerResponse::Judged {
            raw_text,
            score,
            critique,
            finish_reason,
            usage,
        }) => Ok(WorkerSuccess {
            raw_text,
            svg: None,
            finish_reason,
            usage: TokenUsage {
                input_tokens: usage.input_tokens,
                output_tokens: usage.output_tokens,
            },
            judged: Some((score, critique)),
        }),
        Ok(WorkerResponse::Failed {
            code,
            message,
            raw_text,
            ..
        }) => Err(WorkerFailure {
            code: if code == "invalid-json" {
                "provider-error".to_owned()
            } else {
                code
            },
            message,
            raw_text: raw_text.unwrap_or_default(),
        }),
        _ => Err(WorkerFailure {
            code: "worker-error".to_owned(),
            message: "The Nextloop worker returned an unreadable result"
                .to_owned(),
            raw_text: stdout.to_owned(),
        }),
    }
}

#[cfg(test)]
pub(crate) mod testutil {
    use crate::models::{RunMetadata, RunRecord, TokenUsage};
    use uuid::Uuid;

    pub(crate) fn record(id: Uuid, status: &str) -> RunRecord {
        RunRecord {
            meta: RunMetadata {
                id,
                profile_id: Uuid::new_v4(),
                profile_name: "P".to_owned(),
                model_id: "m".to_owned(),
                prompt: "p".to_owned(),
                prompt_hash: "h".to_owned(),
                created_at: "t".to_owned(),
                duration_ms: 0,
                status: status.to_owned(),
                error_code: None,
                error_message: None,
                finish_reason: None,
                usage: TokenUsage {
                    input_tokens: None,
                    output_tokens: None,
                },
                has_svg: status == "succeeded",
                episode_id: None,
                round_index: None,
            },
            raw_response: String::new(),
            svg: if status == "succeeded" {
                Some(format!("<svg>{id}</svg>"))
            } else {
                None
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Real worker stdout samples, produced by running the Python worker
    // code paths (generate_svg/judge_svg with a stub provider) and the
    // packaged worker binary for the failure case.
    const SUCCEEDED_SAMPLE: &str = concat!(
        r#"{"kind":"succeeded","rawText":"<svg xmlns=\"http://www.w3.org/2000/svg\">"#,
        r#"<rect width=\"10\" height=\"10\"/></svg>","#,
        r#""svg":"<?xml version='1.0' encoding='utf-8'?>\n<svg "#,
        r#"xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"10\" "#,
        r#"height=\"10\" /></svg>","finishReason":"stop","#,
        r#""usage":{"inputTokens":11,"outputTokens":22}}"#,
    );
    const JUDGED_SAMPLE: &str = concat!(
        r#"{"kind":"judged","rawText":"{\"score\": 6.5, "#,
        r#"\"critique\": \"flat lighting\"}","#,
        r#""score":6.5,"critique":"flat lighting","finishReason":"stop","#,
        r#""usage":{"inputTokens":11,"outputTokens":22}}"#,
    );
    const FAILED_SAMPLE: &str = concat!(
        r#"{"kind":"failed","code":"invalid-input","#,
        r#""message":"Invalid worker input"}"#,
    );
    #[test]
    fn parses_real_succeeded_worker_stdout() {
        let success = parse_worker_response(SUCCEEDED_SAMPLE).unwrap();
        assert!(success.svg.unwrap().contains("<rect"));
        assert_eq!(success.finish_reason.as_deref(), Some("stop"));
        assert_eq!(success.usage.input_tokens, Some(11));
        assert_eq!(success.usage.output_tokens, Some(22));
        assert!(success.judged.is_none());
    }

    #[test]
    fn parses_real_judged_worker_stdout() {
        let success = parse_worker_response(JUDGED_SAMPLE).unwrap();
        let (score, critique) = success.judged.unwrap();
        assert!((score - 6.5).abs() < f64::EPSILON);
        assert_eq!(critique, "flat lighting");
    }

    #[test]
    fn parses_real_failed_worker_stdout() {
        let failure = parse_worker_response(FAILED_SAMPLE).unwrap_err();
        assert_eq!(failure.code, "invalid-input");
        assert_eq!(failure.message, "Invalid worker input");
    }

    #[test]
    fn payload_omits_unset_optional_parameters() {
        let payload = worker_payload(
            &flood_profile(),
            &Uuid::new_v4(),
            "draw",
            "generate",
        );
        let object = payload.as_object().unwrap();
        for key in [
            "temperature",
            "topP",
            "topK",
            "reasoningEffort",
            "anthropicThinking",
            "thinkingBudgetTokens",
            "extraBody",
        ] {
            assert!(!object.contains_key(key), "{key} must be omitted");
        }
    }
    #[cfg(unix)]
    fn flood_profile() -> ModelProfile {
        ModelProfile {
            id: Uuid::new_v4(),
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
            has_api_key: true,
            legacy_key: false,
        }
    }

    #[cfg(unix)]
    fn spawn_flood_worker(
        bytes: usize,
    ) -> Result<WorkerSpawnResult, WorkerFailure> {
        use std::fs;
        let dir = tempfile::TempDir::new().unwrap();
        let script = dir.path().join("flood-worker.sh");
        fs::write(
            &script,
            format!("#!/bin/sh\nhead -c {bytes} /dev/zero | tr '\\0' 'x'\n"),
        )
        .unwrap();
        let mut permissions = fs::metadata(&script).unwrap().permissions();
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).unwrap();
        let spec = WorkerSpec::Override {
            program: script.to_str().unwrap().to_owned(),
        };
        let active = Arc::new(ActiveRun::new());
        spawn_worker(
            &spec,
            &flood_profile(),
            "key",
            serde_json::json!({}),
            &active,
        )
    }

    #[test]
    fn worker_output_cap_covers_two_max_svgs_with_escaping() {
        // rawText + svg, each up to the worker's 4 MiB SVG limit, each
        // potentially doubled by JSON escaping, plus envelope overhead.
        let worst_case = 2 * 4 * 1024 * 1024 * 2;
        assert!(MAX_WORKER_OUTPUT > worst_case);
    }

    #[cfg(unix)]
    #[test]
    fn worker_output_above_old_8mb_cap_still_accepted() {
        // A legal max-size SVG twice in one response exceeds the old 8 MiB
        // cap; it must not be killed.
        let result = spawn_flood_worker(9 * 1024 * 1024).unwrap();
        assert_eq!(result.stdout.len(), 9 * 1024 * 1024);
    }

    #[cfg(unix)]
    #[test]
    fn worker_output_beyond_cap_is_rejected() {
        let result = spawn_flood_worker(MAX_WORKER_OUTPUT + 1024);
        assert_eq!(result.unwrap_err().code, "worker-error");
    }
    #[cfg(unix)]
    #[test]
    fn pre_cancelled_execute_never_spawns_worker() {
        // A run that was already cancelled must fail as "cancelled"
        // without ever starting a process: classification must not depend
        // on spawn/exit behavior of the worker binary.
        use std::fs;
        let dir = tempfile::TempDir::new().unwrap();
        let marker = dir.path().join("spawned");
        let script = dir.path().join("marker-worker.sh");
        fs::write(
            &script,
            format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
        )
        .unwrap();
        let mut permissions = fs::metadata(&script).unwrap().permissions();
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).unwrap();
        let spec = WorkerSpec::Override {
            program: script.to_str().unwrap().to_owned(),
        };
        let active = Arc::new(ActiveRun::new());
        active.cancel();
        let outcome = execute(
            &spec,
            &flood_profile(),
            "key",
            &Uuid::new_v4(),
            "prompt",
            "judge",
            &active,
        );
        assert_eq!(outcome.unwrap_err().code, "cancelled");
        assert!(!marker.exists());
    }

    #[cfg(unix)]
    #[test]
    fn cancel_before_spawn_registration_still_kills() {
        use std::fs;
        let dir = tempfile::TempDir::new().unwrap();
        let script = dir.path().join("slow-worker.sh");
        fs::write(&script, "#!/bin/sh\nread line\nsleep 30\n").unwrap();
        let mut permissions = fs::metadata(&script).unwrap().permissions();
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).unwrap();
        let spec = WorkerSpec::Override {
            program: script.to_str().unwrap().to_owned(),
        };
        let active = Arc::new(ActiveRun::new());
        active.cancel();
        let started = Instant::now();
        let result = spawn_worker(
            &spec,
            &flood_profile(),
            "key",
            serde_json::json!({}),
            &active,
        );
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().code, "cancelled");
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}

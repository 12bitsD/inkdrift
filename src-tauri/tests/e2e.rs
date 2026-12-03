// End-to-end smoke without any network or paid provider: the real Rust
// runner spawns the fake worker binary, talks the real worker stdio
// contract, persists through the real Store, and reads records back.
//
// Launch with: cargo test --manifest-path src-tauri/Cargo.toml --test e2e

use inkdrift::credentials::FakeBackend;
use inkdrift::models::EpisodeProgressEvent;
use inkdrift::runner::{Runner, WorkerSpec};
use inkdrift::store::Store;
use inkdrift::validate::ProfileInput;
use std::sync::{Arc, Mutex};
use tempfile::TempDir;
use uuid::Uuid;

fn setup() -> (TempDir, Arc<Store>, Arc<Runner>, Uuid) {
    let dir = TempDir::new().unwrap();
    let store = Arc::new(Store::new(
        dir.path().to_path_buf(),
        Arc::new(FakeBackend::default()),
    ));
    store.initialize().unwrap();
    let spec = WorkerSpec::Override {
        program: env!("CARGO_BIN_EXE_fake_worker").to_owned(),
    };
    let runner = Arc::new(Runner::new(spec));
    let profile_id = Uuid::new_v4();
    let input = ProfileInput {
        id: profile_id,
        name: "Fake".to_owned(),
        provider_type: "openai".to_owned(),
        base_url: "http://localhost:9".to_owned(),
        api_route: Some("auto".to_owned()),
        model_id: "fake-model".to_owned(),
        timeout_ms: 60_000,
        max_output_tokens: 1_024,
        temperature: None,
        top_p: None,
        top_k: None,
        reasoning_effort: None,
        anthropic_thinking: None,
        thinking_budget_tokens: None,
        extra_body: None,
        api_key: Some("test-key".to_owned()),
        fork_from_id: None,
    };
    store.save_profile(&input).unwrap();
    (dir, store, runner, profile_id)
}

#[test]
fn generate_persists_and_reads_back() {
    let (_dir, store, runner, profile_id) = setup();
    let record = runner.generate(&store, &profile_id, "a bicycle").unwrap();
    assert_eq!(record.meta.status, "succeeded");
    assert!(record.meta.has_svg);
    // The command layer persists; mirror that here.
    store.save_run(&record).unwrap();
    let loaded = store.get_run(&record.meta.id).unwrap();
    assert!(loaded.svg.unwrap().contains("<rect"));
    let state = store.get_state().unwrap();
    assert_eq!(state.runs.len(), 1);
}

#[test]
fn episode_runs_three_rounds_and_persists_each() {
    let (_dir, store, runner, profile_id) = setup();
    let events: Arc<Mutex<Vec<EpisodeProgressEvent>>> = Arc::default();
    let sink = Arc::clone(&events);
    let episode = runner
        .run_episode(&store, &profile_id, "brief", 3, false, &move |event| {
            sink.lock().unwrap().push(event);
        })
        .unwrap();
    assert_eq!(episode.status, "succeeded");
    assert_eq!(episode.round_run_ids.len(), 3);
    for (index, run_id) in episode.round_run_ids.iter().enumerate() {
        let record = store.get_run(run_id).unwrap();
        assert_eq!(record.meta.status, "succeeded");
        assert_eq!(record.meta.round_index, Some(index as u32 + 1));
        assert_eq!(record.meta.episode_id, Some(episode.id));
    }
    // Later rounds refine: their prompt embeds the previous SVG.
    let second = store.get_run(&episode.round_run_ids[1]).unwrap();
    assert!(second.meta.prompt.contains("<previous-svg>"));
    let progress = events.lock().unwrap();
    let round_events: Vec<_> = progress
        .iter()
        .filter(|event| event.run_id.is_some())
        .collect();
    assert_eq!(round_events.len(), 3);
}

#[cfg(unix)]
#[test]
fn judge_allows_concurrent_frames_on_same_profile() {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    let (_dir, store, _runner, profile_id) = setup();
    let gate = TempDir::new().unwrap();
    let release = gate.path().join("release");
    let started = gate.path().join("started");
    let script = gate.path().join("gated-worker.sh");
    let judged = concat!(
        r#"{\"kind\":\"judged\",\"rawText\":\"{\\\"score\\\":6.0,\\\"critique\\\":\\\"ok\\\"}\","#,
        r#"\"score\":6.0,\"critique\":\"ok\",\"finishReason\":\"stop\",\"usage\":{\"inputTokens\":1,\"outputTokens\":1}}"#,
    );
    let svg = "<svg xmlns=\\\"http://www.w3.org/2000/svg\\\"/>";
    let body = format!(
        "#!/bin/sh\ninput=$(cat)\ncase \"$input\" in\n  *'\"task\":\"judge\"'*)\n    echo start >> '{}'\n    while [ ! -f '{}' ]; do sleep 0.02; done\n    echo '{judged}' ;;\n  *)\n    echo '{{\"kind\":\"succeeded\",\"rawText\":\"{svg}\",\"svg\":\"{svg}\",\"finishReason\":\"stop\",\"usage\":{{\"inputTokens\":1,\"outputTokens\":1}}}}' ;;\nesac\n",
        started.display(),
        release.display(),
    );
    let mut file = std::fs::File::create(&script).unwrap();
    file.write_all(body.as_bytes()).unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();

    let runner = Arc::new(Runner::new(WorkerSpec::Override {
        program: script.to_str().unwrap().to_owned(),
    }));
    let first = runner.generate(&store, &profile_id, "first").unwrap();
    let second = runner.generate(&store, &profile_id, "second").unwrap();
    store.save_run(&first).unwrap();
    store.save_run(&second).unwrap();

    let spawn_judge = |run_id: Uuid| {
        let r = Arc::clone(&runner);
        let s = Arc::clone(&store);
        std::thread::spawn(move || r.judge(&s, &run_id, &profile_id))
    };
    let handle1 = spawn_judge(first.meta.id);
    let handle2 = spawn_judge(second.meta.id);
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let count = std::fs::read_to_string(&started)
            .map(|text| text.lines().count())
            .unwrap_or(0);
        if count >= 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    std::fs::write(&release, b"go").unwrap();
    let first_result = handle1.join().unwrap();
    let second_result = handle2.join().unwrap();
    assert!(first_result.is_ok(), "{first_result:?}");
    assert!(second_result.is_ok(), "{second_result:?}");
}

#[test]
fn judge_scores_a_run_with_frozen_identity() {
    let (_dir, store, runner, profile_id) = setup();
    let record = runner.generate(&store, &profile_id, "a bicycle").unwrap();
    store.save_run(&record).unwrap();
    let score = runner.judge(&store, &record.meta.id, &profile_id).unwrap();
    assert_eq!(score.status, "succeeded");
    assert!(score.self_judge);
    assert!(score.dimensions.is_none());
    assert!((score.overall.unwrap() - 6.5).abs() < f64::EPSILON);
    let scores = store.get_scores(&record.meta.id).unwrap();
    assert_eq!(scores.len(), 1);
    assert_eq!(scores[0].judge_model_id, "fake-model");
    assert_eq!(scores[0].judge_prompt_version, "judge-v2-strict");
}

#[test]
fn delete_run_mid_episode_does_not_resurrect_reference() {
    let (_dir, store, runner, profile_id) = setup();
    let store_clone = Arc::clone(&store);
    let episode = runner
        .run_episode(&store, &profile_id, "brief", 3, false, &move |event| {
            // Delete round 1 right after it lands; the final status update
            // must not bring the reference back.
            if event.round_index == 1 {
                if let Some(run_id) = event.run_id {
                    store_clone.delete_run(&run_id).unwrap();
                }
            }
        })
        .unwrap();
    assert_eq!(episode.status, "succeeded");
    assert_eq!(episode.round_run_ids.len(), 2);
    let state = store.get_state().unwrap();
    assert_eq!(state.episodes[0].round_run_ids.len(), 2);
    for run_id in &episode.round_run_ids {
        assert!(store.get_run(run_id).is_ok());
    }
}

#[test]
fn episode_persistence_failure_fails_run_without_dangling_ids() {
    let (dir, store, runner, profile_id) = setup();
    // Break the history directory: save_run fails after the (successful)
    // first model call, and the episode must fail instead of continuing
    // to burn paid rounds.
    std::fs::remove_dir_all(dir.path().join("history")).unwrap();
    std::fs::write(dir.path().join("history"), b"not a directory").unwrap();
    let result =
        runner.run_episode(&store, &profile_id, "brief", 5, false, &|_| {});
    assert!(result.is_err());
    let raw =
        std::fs::read_to_string(dir.path().join("episodes.json")).unwrap();
    let index: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let episode = &index["episodes"][0];
    assert_eq!(episode["status"], "failed");
    assert_eq!(episode["roundRunIds"].as_array().unwrap().len(), 0);
    assert!(episode["errorMessage"].is_string());
}

#[test]
fn cancel_episode_keeps_completed_rounds() {
    let (_dir, store, runner, profile_id) = setup();
    // Cancel from inside the progress callback after round 1 lands.
    let runner_clone = Arc::clone(&runner);
    let episode = runner
        .run_episode(&store, &profile_id, "brief", 50, false, &move |event| {
            if event.round_index == 1 && event.run_id.is_some() {
                runner_clone.cancel_episode(&event.episode_id);
            }
        })
        .unwrap();
    assert_eq!(episode.status, "cancelled");
    assert_eq!(episode.round_run_ids.len(), 1);
    assert!(store.get_run(&episode.round_run_ids[0]).is_ok());
}

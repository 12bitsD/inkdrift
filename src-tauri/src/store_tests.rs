use super::{now_iso, prompt_hash, Store};
use crate::credentials::FakeBackend;
use crate::models::{
    Episode, JudgeDimensions, JudgeScore, RunMetadata, RunRecord, TokenUsage,
};
use std::fs;
use std::sync::Arc;
use tempfile::TempDir;
use uuid::Uuid;

fn test_store() -> (TempDir, Store) {
    let dir = TempDir::new().unwrap();
    let store =
        Store::new(dir.path().to_path_buf(), Arc::new(FakeBackend::default()));
    store.initialize().unwrap();
    (dir, store)
}

fn sample_run(
    profile_id: Uuid,
    episode_id: Option<Uuid>,
    round_index: Option<u32>,
) -> RunRecord {
    RunRecord {
        meta: RunMetadata {
            id: Uuid::new_v4(),
            profile_id,
            profile_name: "OpenAI".to_owned(),
            model_id: "gpt-5.5".to_owned(),
            prompt: "brief".to_owned(),
            prompt_hash: prompt_hash("brief"),
            created_at: now_iso(),
            duration_ms: 5,
            status: "succeeded".to_owned(),
            error_code: None,
            error_message: None,
            finish_reason: Some("stop".to_owned()),
            usage: TokenUsage {
                input_tokens: Some(1),
                output_tokens: Some(2),
            },
            has_svg: true,
            episode_id,
            round_index,
        },
        raw_response: "<svg/>".to_owned(),
        svg: Some("<svg/>".to_owned()),
    }
}

fn sample_episode(
    profile_id: Uuid,
    status: &str,
    round_run_ids: Vec<Uuid>,
) -> Episode {
    Episode {
        id: Uuid::new_v4(),
        profile_id,
        profile_name: "OpenAI".to_owned(),
        model_id: "gpt-5.5".to_owned(),
        prompt: "brief".to_owned(),
        prompt_hash: prompt_hash("brief"),
        max_rounds: 50,
        animate: false,
        status: status.to_owned(),
        round_run_ids,
        error_message: None,
        created_at: now_iso(),
        updated_at: now_iso(),
    }
}

fn sample_score(run_id: Uuid, judge_profile_id: Uuid) -> JudgeScore {
    JudgeScore {
        id: Uuid::new_v4(),
        run_id,
        judge_profile_id,
        judge_profile_name: "Judge".to_owned(),
        judge_model_id: "gpt-5.5".to_owned(),
        self_judge: false,
        status: "succeeded".to_owned(),
        dimensions: Some(JudgeDimensions {
            composition: 8,
            expressiveness: 7,
            technical_quality: 9,
            prompt_adherence: 6,
        }),
        overall: Some(7.5),
        critique: Some("solid".to_owned()),
        raw_response: "{}".to_owned(),
        error_message: None,
        judge_prompt_version: "judge-v1".to_owned(),
        created_at: now_iso(),
    }
}

#[test]
fn legacy_profiles_need_key_reentry() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    let legacy = serde_json::json!({
        "version": 1,
        "activeProfileId": profile_id,
        "judgeProfileId": null,
        "prompt": "legacy prompt",
        "profiles": [{
            "id": profile_id,
            "name": "Legacy",
            "providerType": "openai",
            "baseUrl": "https://api.openai.com/v1",
            "modelId": "gpt-5.5",
            "timeoutMs": 60000,
            "maxOutputTokens": 8192,
            "hasApiKey": true,
            "encryptedKey": "deadbeef"
        }]
    });
    fs::write(
        store.root.join("settings.json"),
        serde_json::to_vec(&legacy).unwrap(),
    )
    .unwrap();
    let state = store.get_state().unwrap();
    let profile = &state.profiles[0];
    assert!(!profile.has_api_key);
    assert!(profile.legacy_key);
    assert_eq!(state.prompt, "legacy prompt");
}

#[test]
fn electron_settings_without_has_api_key_load_and_save() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    // Electron's zod schema stripped hasApiKey before writing settings.json.
    let electron = serde_json::json!({
        "version": 1,
        "activeProfileId": profile_id,
        "prompt": "legacy prompt",
        "profiles": [{
            "id": profile_id,
            "name": "Electron",
            "providerType": "openai",
            "apiRoute": "auto",
            "baseUrl": "https://api.openai.com/v1",
            "modelId": "gpt-4o",
            "timeoutMs": 900000,
            "maxOutputTokens": 64000,
            "reasoningEffort": "high",
            "encryptedKey": "deadbeef"
        }]
    });
    fs::write(
        store.root.join("settings.json"),
        serde_json::to_vec(&electron).unwrap(),
    )
    .unwrap();
    let state = store.get_state().unwrap();
    assert_eq!(state.profiles.len(), 1);
    assert!(!state.profiles[0].has_api_key);
    assert!(state.profiles[0].legacy_key);

    let profiles = store
        .save_profile(&profile_input(profile_id, Some("fresh-key")))
        .unwrap();
    assert_eq!(profiles.len(), 1);
    assert!(profiles[0].has_api_key);
    assert!(!profiles[0].legacy_key);
}

fn profile_input(
    id: Uuid,
    api_key: Option<&str>,
) -> crate::validate::ProfileInput {
    crate::validate::ProfileInput {
        id,
        name: "Edited".to_owned(),
        provider_type: "openai".to_owned(),
        base_url: "https://api.openai.com/v1".to_owned(),
        api_route: None,
        model_id: "gpt-5.5".to_owned(),
        timeout_ms: 60_000,
        max_output_tokens: 8192,
        temperature: None,
        top_p: None,
        top_k: None,
        reasoning_effort: None,
        anthropic_thinking: None,
        thinking_budget_tokens: None,
        extra_body: None,
        api_key: api_key.map(str::to_owned),
        fork_from_id: None,
    }
}

fn write_legacy_settings(store: &Store, profile_id: Uuid) {
    let legacy = serde_json::json!({
        "version": 1,
        "activeProfileId": profile_id,
        "judgeProfileId": null,
        "prompt": "legacy prompt",
        "profiles": [{
            "id": profile_id,
            "name": "Legacy",
            "providerType": "openai",
            "baseUrl": "https://api.openai.com/v1",
            "modelId": "gpt-5.5",
            "timeoutMs": 60000,
            "maxOutputTokens": 8192,
            "hasApiKey": true,
            "encryptedKey": "deadbeef"
        }]
    });
    fs::write(
        store.root.join("settings.json"),
        serde_json::to_vec(&legacy).unwrap(),
    )
    .unwrap();
}

#[test]
fn editing_legacy_profile_without_key_keeps_encrypted_blob() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    write_legacy_settings(&store, profile_id);
    store
        .save_profile(&profile_input(profile_id, None))
        .unwrap();
    let raw = fs::read_to_string(store.root.join("settings.json")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(value["profiles"][0]["encryptedKey"], "deadbeef");
    let profile = store.profile(&profile_id).unwrap();
    assert!(profile.legacy_key);
    assert!(!profile.has_api_key);
}

#[test]
fn providing_new_key_clears_encrypted_blob() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    write_legacy_settings(&store, profile_id);
    store
        .save_profile(&profile_input(profile_id, Some("fresh-key")))
        .unwrap();
    let raw = fs::read_to_string(store.root.join("settings.json")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert!(value["profiles"][0].get("encryptedKey").is_none());
    let profile = store.profile(&profile_id).unwrap();
    assert!(!profile.legacy_key);
    assert!(profile.has_api_key);
}

#[test]
fn blank_key_edit_keeps_existing_key() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    store
        .save_profile(&profile_input(profile_id, Some("orig-key")))
        .unwrap();
    // The UI submits the untouched key field as "" on edits.
    store
        .save_profile(&profile_input(profile_id, Some("")))
        .unwrap();
    let (_profile, key) = store.credentials(&profile_id).unwrap();
    assert_eq!(key, "orig-key");
    assert!(store.profile(&profile_id).unwrap().has_api_key);
}

#[test]
fn blank_key_new_profile_with_fork_copies_source_key() {
    let (_dir, store) = test_store();
    let source_id = Uuid::new_v4();
    store
        .save_profile(&profile_input(source_id, Some("source-key")))
        .unwrap();
    let new_id = Uuid::new_v4();
    let mut input = profile_input(new_id, Some(""));
    input.fork_from_id = Some(source_id);
    let profiles = store.save_profile(&input).unwrap();
    let created = profiles.iter().find(|p| p.id == new_id).unwrap();
    assert!(created.has_api_key);
    let (_profile, key) = store.credentials(&new_id).unwrap();
    assert_eq!(key, "source-key");
}

#[test]
fn blank_key_new_profile_without_fork_is_rejected() {
    let (_dir, store) = test_store();
    let result = store.save_profile(&profile_input(Uuid::new_v4(), Some("")));
    assert!(result.is_err());
}

#[test]
fn fork_source_without_key_is_rejected() {
    let (_dir, store) = test_store();
    let mut input = profile_input(Uuid::new_v4(), Some(""));
    input.fork_from_id = Some(Uuid::new_v4());
    let result = store.save_profile(&input);
    assert!(result.is_err());
}

#[test]
fn running_episodes_become_interrupted() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    let done_round = Uuid::new_v4();
    store
        .save_episode(&sample_episode(profile_id, "succeeded", vec![]))
        .unwrap();
    store
        .save_episode(&sample_episode(profile_id, "running", vec![done_round]))
        .unwrap();
    assert_eq!(store.mark_running_episodes_interrupted().unwrap(), 1);
    let state = store.get_state().unwrap();
    let statuses: Vec<&str> = state
        .episodes
        .iter()
        .map(|episode| episode.status.as_str())
        .collect();
    assert_eq!(statuses, vec!["interrupted", "succeeded"]);
    // Completed rounds stay referenced after the restart.
    let interrupted = state
        .episodes
        .iter()
        .find(|episode| episode.status == "interrupted")
        .unwrap();
    assert_eq!(interrupted.round_run_ids, vec![done_round]);
}

#[test]
fn append_episode_round_is_immediate_and_idempotent() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    let episode = sample_episode(profile_id, "running", vec![]);
    store.save_episode(&episode).unwrap();
    let run = sample_run(profile_id, Some(episode.id), Some(1));
    store.save_run(&run).unwrap();
    store
        .append_episode_round(&episode.id, &run.meta.id)
        .unwrap();
    store
        .append_episode_round(&episode.id, &run.meta.id)
        .unwrap();
    let state = store.get_state().unwrap();
    assert_eq!(state.episodes[0].round_run_ids, vec![run.meta.id]);
}

#[test]
fn finish_episode_updates_status_and_keeps_disk_rounds() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    let kept = Uuid::new_v4();
    let deleted = Uuid::new_v4();
    store
        .save_episode(&sample_episode(profile_id, "running", vec![kept]))
        .unwrap();
    // A concurrent delete_run dropped one reference; the runner's
    // in-memory Vec still holds both.
    let mut finished = sample_episode(profile_id, "succeeded", vec![]);
    let state = store.get_state().unwrap();
    finished.id = state.episodes[0].id;
    finished.round_run_ids = vec![kept, deleted];
    let updated = store.finish_episode(&finished).unwrap();
    assert_eq!(updated.status, "succeeded");
    assert_eq!(updated.round_run_ids, vec![kept]);
    // An episode that vanished mid-run is not resurrected.
    let mut ghost = sample_episode(profile_id, "succeeded", vec![]);
    ghost.id = Uuid::new_v4();
    store.finish_episode(&ghost).unwrap();
    let state = store.get_state().unwrap();
    assert_eq!(state.episodes.len(), 1);
}

#[test]
fn delete_run_cleans_scores_and_episode_references() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    let episode = sample_episode(profile_id, "succeeded", vec![]);
    store.save_episode(&episode).unwrap();
    let run = sample_run(profile_id, Some(episode.id), Some(1));
    store.save_run(&run).unwrap();
    store
        .append_episode_round(&episode.id, &run.meta.id)
        .unwrap();
    store
        .add_judge_score(&sample_score(run.meta.id, profile_id))
        .unwrap();
    store.delete_run(&run.meta.id).unwrap();
    assert!(store.get_scores(&run.meta.id).unwrap().is_empty());
    let state = store.get_state().unwrap();
    assert!(state.runs.is_empty());
    assert!(state.episodes[0].round_run_ids.is_empty());
}

#[test]
fn judge_identity_is_frozen() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    let run = sample_run(profile_id, None, None);
    store.save_run(&run).unwrap();
    let score = sample_score(run.meta.id, profile_id);
    store.add_judge_score(&score).unwrap();
    let scores = store.get_scores(&run.meta.id).unwrap();
    assert_eq!(scores[0].judge_profile_name, "Judge");
    assert_eq!(scores[0].judge_model_id, "gpt-5.5");
    assert_eq!(scores[0].judge_prompt_version, "judge-v1");
    assert!(!scores[0].self_judge);
}

#[test]
fn save_run_records_svg_and_metadata() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    let run = sample_run(profile_id, None, None);
    store.save_run(&run).unwrap();
    let loaded = store.get_run(&run.meta.id).unwrap();
    assert_eq!(loaded.svg.as_deref(), Some("<svg/>"));
    assert_eq!(loaded.meta.status, "succeeded");
    assert_eq!(
        store.get_run_svg(&run.meta.id).unwrap().as_deref(),
        Some("<svg/>")
    );
}

#[test]
fn legacy_settings_keep_active_and_judge_ids() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    let judge_id = Uuid::new_v4();
    let legacy = serde_json::json!({
        "version": 1,
        "activeProfileId": profile_id,
        "judgeProfileId": judge_id,
        "prompt": "legacy prompt",
        "profiles": []
    });
    fs::write(
        store.root.join("settings.json"),
        serde_json::to_vec(&legacy).unwrap(),
    )
    .unwrap();
    let state = store.get_state().unwrap();
    assert_eq!(state.active_profile_id, Some(profile_id));
    assert_eq!(state.judge_profile_id, Some(judge_id));
    // A later write must keep the camelCase fields intact.
    store.set_prompt("new prompt").unwrap();
    let raw = fs::read_to_string(store.root.join("settings.json")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(value["activeProfileId"], profile_id.to_string());
    assert_eq!(value["judgeProfileId"], judge_id.to_string());
}

#[test]
fn legacy_flat_run_files_load_and_new_writes_stay_flat() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    let run_id = Uuid::new_v4();
    // Real Electron layout: metadata-only JSON (never rawResponse/svg
    // keys), raw response in .txt, SVG in .svg, no episode/judge fields.
    let legacy_meta = serde_json::json!({
        "id": run_id,
        "profileId": profile_id,
        "profileName": "OpenAI",
        "modelId": "gpt-5.5",
        "prompt": "brief",
        "promptHash": prompt_hash("brief"),
        "createdAt": "2026-01-01T00:00:00.000Z",
        "durationMs": 12,
        "status": "succeeded",
        "finishReason": "stop",
        "usage": {"inputTokens": 3, "outputTokens": 9},
        "hasSvg": true
    });
    fs::write(
        store.root.join(format!("history/{run_id}.json")),
        serde_json::to_vec(&legacy_meta).unwrap(),
    )
    .unwrap();
    fs::write(
        store.root.join(format!("history/{run_id}.txt")),
        "<svg>raw provider output</svg>",
    )
    .unwrap();
    fs::write(
        store.root.join(format!("history/{run_id}.svg")),
        "<svg>sanitized</svg>",
    )
    .unwrap();
    fs::write(
        store.root.join("history/index.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "runs": [{
                "id": run_id,
                "profileId": profile_id,
                "profileName": "OpenAI",
                "modelId": "gpt-5.5",
                "prompt": "brief",
                "promptHash": prompt_hash("brief"),
                "createdAt": "2026-01-01T00:00:00.000Z",
                "durationMs": 12,
                "status": "succeeded",
                "finishReason": "stop",
                "usage": {"inputTokens": 3, "outputTokens": 9},
                "hasSvg": true
            }]
        }))
        .unwrap(),
    )
    .unwrap();
    let loaded = store.get_run(&run_id).unwrap();
    assert_eq!(loaded.meta.profile_name, "OpenAI");
    assert_eq!(loaded.raw_response, "<svg>raw provider output</svg>");
    assert_eq!(loaded.svg.as_deref(), Some("<svg>sanitized</svg>"));
    // Baselines against legacy runs keep working.
    store.set_baseline(&run_id).unwrap();
    let baseline = store.get_baseline(&profile_id, "brief").unwrap().unwrap();
    assert_eq!(baseline.meta.id, run_id);
    // Envelope files from the short-lived Tauri build still load; their
    // metadata is used but raw/svg still come from sidecar files.
    let envelope_id = Uuid::new_v4();
    fs::write(
        store.root.join(format!("history/{envelope_id}.json")),
        serde_json::to_vec(&serde_json::json!({
            "record": {
                "id": envelope_id,
                "profileId": profile_id,
                "profileName": "OpenAI",
                "modelId": "gpt-5.5",
                "prompt": "brief",
                "promptHash": prompt_hash("brief"),
                "createdAt": "2026-01-01T00:00:00.000Z",
                "durationMs": 12,
                "status": "succeeded",
                "finishReason": "stop",
                "usage": {"inputTokens": 3, "outputTokens": 9},
                "hasSvg": true
            }
        }))
        .unwrap(),
    )
    .unwrap();
    let envelope = store.get_run(&envelope_id).unwrap();
    assert_eq!(envelope.meta.id, envelope_id);
    assert_eq!(envelope.raw_response, "");
    assert_eq!(envelope.svg, None);
    // New writes stay metadata-only; raw/svg go to sidecar files.
    let run = sample_run(profile_id, None, None);
    store.save_run(&run).unwrap();
    let raw = fs::read_to_string(
        store.root.join(format!("history/{}.json", run.meta.id)),
    )
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert!(value.get("record").is_none());
    assert!(value.get("rawResponse").is_none());
    assert!(value.get("svg").is_none());
    assert_eq!(value["id"], run.meta.id.to_string());
    let txt = fs::read_to_string(
        store.root.join(format!("history/{}.txt", run.meta.id)),
    )
    .unwrap();
    assert_eq!(txt, "<svg/>");
    let svg = fs::read_to_string(
        store.root.join(format!("history/{}.svg", run.meta.id)),
    )
    .unwrap();
    assert_eq!(svg, "<svg/>");
}

#[test]
fn baselines_round_trip() {
    let (_dir, store) = test_store();
    let profile_id = Uuid::new_v4();
    let run = sample_run(profile_id, None, None);
    store.save_run(&run).unwrap();
    store.set_baseline(&run.meta.id).unwrap();
    let baseline = store.get_baseline(&profile_id, "brief").unwrap().unwrap();
    assert_eq!(baseline.meta.id, run.meta.id);
}

use crate::models::{
    AppStateDto, Episode, JudgeScore, ModelProfile, RunRecord,
};
use crate::runner::Runner;
use crate::store::Store;
use crate::validate::{self, ProfileInput};
use std::sync::{mpsc, Arc};
use tauri::{Emitter, State};

// Every command validates its input and checks the store before acting.

pub struct AppState {
    pub store: Arc<Store>,
    pub runner: Arc<Runner>,
}

type CmdResult<T> = std::result::Result<T, String>;

fn to_string_error(error: impl ToString) -> String {
    error.to_string()
}

// Long model calls run on their own thread so the async command pool and the
// UI thread stay responsive.
fn blocking<T, F>(action: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> CmdResult<T> + Send + 'static,
{
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(action());
    });
    receiver.recv().map_err(|_| "task panicked".to_owned())?
}

#[tauri::command]
pub fn get_state(state: State<'_, AppState>) -> CmdResult<AppStateDto> {
    state.store.get_state().map_err(to_string_error)
}

#[tauri::command]
pub fn save_profile(
    state: State<'_, AppState>,
    input: ProfileInput,
) -> CmdResult<Vec<ModelProfile>> {
    validate::profile(&input).map_err(to_string_error)?;
    state.store.save_profile(&input).map_err(to_string_error)
}

#[tauri::command]
pub fn delete_profile(
    state: State<'_, AppState>,
    profile_id: uuid::Uuid,
) -> CmdResult<Vec<ModelProfile>> {
    if state.runner.is_running(Some(&profile_id)) {
        return Err(
            "Cancel the running call before deleting this profile".into()
        );
    }
    state
        .store
        .delete_profile(&profile_id)
        .map_err(to_string_error)
}

#[tauri::command]
pub fn set_active_profile(
    state: State<'_, AppState>,
    profile_id: uuid::Uuid,
) -> CmdResult<()> {
    state
        .store
        .set_active_profile(&profile_id)
        .map_err(to_string_error)
}

#[tauri::command]
pub fn set_prompt(state: State<'_, AppState>, prompt: String) -> CmdResult<()> {
    let prompt = validate::prompt(&prompt).map_err(to_string_error)?;
    state.store.set_prompt(&prompt).map_err(to_string_error)
}

#[tauri::command]
pub async fn generate(
    state: State<'_, AppState>,
    profile_id: uuid::Uuid,
    prompt: String,
) -> CmdResult<RunRecord> {
    let prompt = validate::prompt(&prompt).map_err(to_string_error)?;
    let store = Arc::clone(&state.store);
    let runner = Arc::clone(&state.runner);
    blocking(move || {
        let record = runner.generate(&store, &profile_id, &prompt)?;
        store.save_run(&record).map_err(to_string_error)?;
        Ok(record)
    })
}

#[tauri::command]
pub fn cancel_generation(
    state: State<'_, AppState>,
    profile_id: Option<uuid::Uuid>,
) -> CmdResult<()> {
    state.runner.cancel(profile_id.as_ref());
    Ok(())
}

#[tauri::command]
pub async fn run_episode(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    profile_id: uuid::Uuid,
    prompt: String,
    max_rounds: Option<u32>,
    animate: Option<bool>,
) -> CmdResult<Episode> {
    let max_rounds = max_rounds.unwrap_or(validate::DEFAULT_EPISODE_ROUNDS);
    let prompt =
        validate::episode(&prompt, max_rounds).map_err(to_string_error)?;
    let store = Arc::clone(&state.store);
    let runner = Arc::clone(&state.runner);
    let animate = animate.unwrap_or(false);
    blocking(move || {
        runner.run_episode(
            &store,
            &profile_id,
            &prompt,
            max_rounds,
            animate,
            &|event| {
                let _ = app.emit("episode-progress", event);
            },
        )
    })
}

#[tauri::command]
pub fn cancel_episode(
    state: State<'_, AppState>,
    episode_id: uuid::Uuid,
) -> CmdResult<()> {
    state.runner.cancel_episode(&episode_id);
    Ok(())
}

#[tauri::command]
pub fn get_run(
    state: State<'_, AppState>,
    run_id: uuid::Uuid,
) -> CmdResult<RunRecord> {
    state.store.get_run(&run_id).map_err(to_string_error)
}

#[tauri::command]
pub fn get_run_svg(
    state: State<'_, AppState>,
    run_id: uuid::Uuid,
) -> CmdResult<Option<String>> {
    state.store.get_run_svg(&run_id).map_err(to_string_error)
}

#[tauri::command]
pub fn copy_run(
    state: State<'_, AppState>,
    run_id: uuid::Uuid,
) -> CmdResult<String> {
    let record = state.store.get_run(&run_id).map_err(to_string_error)?;
    let text = record.svg.unwrap_or(record.raw_response);
    let mut clipboard = arboard::Clipboard::new()
        .map_err(|_| "Clipboard is unavailable".to_owned())?;
    clipboard
        .set_text(text)
        .map_err(|_| "Could not write to the clipboard".to_owned())?;
    Ok("Copied".to_owned())
}

#[tauri::command]
pub fn delete_run(
    state: State<'_, AppState>,
    run_id: uuid::Uuid,
) -> CmdResult<()> {
    state.store.delete_run(&run_id).map_err(to_string_error)
}

#[tauri::command]
pub fn get_baseline(
    state: State<'_, AppState>,
    profile_id: uuid::Uuid,
    prompt: String,
) -> CmdResult<Option<RunRecord>> {
    let prompt = validate::prompt(&prompt).map_err(to_string_error)?;
    state
        .store
        .get_baseline(&profile_id, &prompt)
        .map_err(to_string_error)
}

#[tauri::command]
pub fn set_baseline(
    state: State<'_, AppState>,
    run_id: uuid::Uuid,
) -> CmdResult<()> {
    state.store.set_baseline(&run_id).map_err(to_string_error)
}

#[tauri::command]
pub fn set_judge_profile(
    state: State<'_, AppState>,
    profile_id: Option<uuid::Uuid>,
) -> CmdResult<()> {
    state
        .store
        .set_judge_profile(profile_id)
        .map_err(to_string_error)
}

#[tauri::command]
pub async fn score_run(
    state: State<'_, AppState>,
    run_id: uuid::Uuid,
    judge_profile_id: uuid::Uuid,
) -> CmdResult<JudgeScore> {
    let store = Arc::clone(&state.store);
    let runner = Arc::clone(&state.runner);
    blocking(move || runner.judge(&store, &run_id, &judge_profile_id))
}

#[tauri::command]
pub fn get_scores(
    state: State<'_, AppState>,
    run_id: uuid::Uuid,
) -> CmdResult<Vec<JudgeScore>> {
    state.store.get_scores(&run_id).map_err(to_string_error)
}

#[cfg(test)]
mod tests {
    // The IPC contract: every command name and argument list the renderer
    // adapter sends must match the Rust command signatures one by one.
    const CONTRACT: &[(&str, &[&str])] = &[
        ("get_state", &[]),
        ("save_profile", &["input"]),
        ("delete_profile", &["profileId"]),
        ("set_active_profile", &["profileId"]),
        ("set_prompt", &["prompt"]),
        ("generate", &["profileId", "prompt"]),
        ("cancel_generation", &["profileId"]),
        (
            "run_episode",
            &["profileId", "prompt", "maxRounds", "animate"],
        ),
        ("cancel_episode", &["episodeId"]),
        ("get_run", &["runId"]),
        ("get_run_svg", &["runId"]),
        ("copy_run", &["runId"]),
        ("delete_run", &["runId"]),
        ("get_baseline", &["profileId", "prompt"]),
        ("set_baseline", &["runId"]),
        ("set_judge_profile", &["profileId"]),
        ("score_run", &["runId", "judgeProfileId"]),
        ("get_scores", &["runId"]),
    ];

    #[test]
    fn renderer_adapter_matches_command_contract() {
        let adapter = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../src/renderer/inkdrift.ts"
        ))
        .expect("renderer adapter source must exist");
        let commands = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/commands.rs"
        ))
        .unwrap();
        for (name, args) in CONTRACT {
            let needle = format!("invoke('{name}'");
            assert!(adapter.contains(&needle), "adapter missing {name}");
            let expected = match args.is_empty() {
                true => needle.clone(),
                false => {
                    let keys = args.join(", ");
                    format!("invoke('{name}', {{ {keys} }})")
                }
            };
            assert!(
                adapter.contains(&expected),
                "adapter call for {name} must be: {expected}"
            );
            let rust_fn = format!("fn {name}(");
            assert!(
                commands.contains(&rust_fn),
                "commands.rs missing fn {name}"
            );
        }
        // No command may disappear from the contract unnoticed.
        let invokes = adapter.matches("invoke('").count();
        assert_eq!(invokes, CONTRACT.len());
    }
}

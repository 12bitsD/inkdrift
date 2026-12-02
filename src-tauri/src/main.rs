#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use inkdrift::commands::AppState;
use inkdrift::credentials::KeyringBackend;
use inkdrift::runner::{Runner, WorkerSpec};
use inkdrift::store::Store;
use std::sync::Arc;
use tauri::Manager;

fn worker_spec(app: &mut tauri::App) -> WorkerSpec {
    if let Ok(program) = std::env::var("INKDRIFT_WORKER") {
        return WorkerSpec::Override { program };
    }
    if cfg!(debug_assertions) {
        let root = env!("CARGO_MANIFEST_DIR");
        let python = if cfg!(target_os = "windows") {
            format!("{root}/../.venv/Scripts/python.exe")
        } else {
            format!("{root}/../.venv/bin/python")
        };
        return WorkerSpec::DevPython {
            python,
            pythonpath: format!("{root}/../worker/src"),
        };
    }
    let dir = app
        .path()
        .resource_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    WorkerSpec::Packaged {
        dir: dir.join("inkdrift-worker"),
    }
}

fn main() {
    let store =
        Store::new(Store::legacy_user_data_dir(), Arc::new(KeyringBackend));
    if let Err(error) = store.initialize() {
        eprintln!("store initialization failed: {error}");
        std::process::exit(1);
    }
    if let Err(error) = store.mark_running_episodes_interrupted() {
        eprintln!("episode recovery failed: {error}");
    }
    let store = Arc::new(store);
    tauri::Builder::default()
        .setup(move |app| {
            let state = AppState {
                store: Arc::clone(&store),
                runner: Arc::new(Runner::new(worker_spec(app))),
            };
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inkdrift::commands::get_state,
            inkdrift::commands::save_profile,
            inkdrift::commands::delete_profile,
            inkdrift::commands::set_active_profile,
            inkdrift::commands::set_prompt,
            inkdrift::commands::generate,
            inkdrift::commands::cancel_generation,
            inkdrift::commands::run_episode,
            inkdrift::commands::cancel_episode,
            inkdrift::commands::get_run,
            inkdrift::commands::get_run_svg,
            inkdrift::commands::copy_run,
            inkdrift::commands::delete_run,
            inkdrift::commands::get_baseline,
            inkdrift::commands::set_baseline,
            inkdrift::commands::set_judge_profile,
            inkdrift::commands::score_run,
            inkdrift::commands::get_scores,
        ])
        .run(tauri::generate_context!())
        .expect("error while running InkDrift");
}

use crate::episode::{episode_loop, ANIMATION_HINT};
use crate::judge::run_judge;
use crate::models::{Episode, EpisodeProgressEvent, JudgeScore, RunRecord};
use crate::store::{now_iso, prompt_hash, Store};
use crate::worker::run_once;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

// Coordinates runs: the active-run registry, cancellation, and the public
// generate/episode/judge entry points. Worker IPC lives in worker.rs, the
// episode round loop in episode.rs, judging in judge.rs.

// How the Python worker is launched. Resolved once at startup: an explicit
// override, the dev virtualenv, or the PyInstaller onedir shipped as a
// bundled resource.
pub enum WorkerSpec {
    Override { program: String },
    DevPython { python: String, pythonpath: String },
    Packaged { dir: PathBuf },
}

pub struct ActiveRun {
    pub(crate) cancelled: AtomicBool,
    pub(crate) child: Mutex<Option<Child>>,
}

impl ActiveRun {
    pub(crate) fn new() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            child: Mutex::new(None),
        }
    }

    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.child.lock() {
            if let Some(child) = guard.as_mut() {
                let _ = child.kill();
            }
        }
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

pub struct Runner {
    spec: WorkerSpec,
    active: Mutex<HashMap<String, Arc<ActiveRun>>>,
}

impl Runner {
    pub fn new(spec: WorkerSpec) -> Self {
        Self {
            spec,
            active: Mutex::new(HashMap::new()),
        }
    }

    pub fn is_running(&self, profile_id: Option<&Uuid>) -> bool {
        let active = self.active.lock().unwrap();
        match profile_id {
            None => !active.is_empty(),
            Some(id) => {
                let key = id.to_string();
                active.contains_key(&key)
                    || active.keys().any(|k| {
                        k.starts_with(&format!("judge:{key}:"))
                            || k.starts_with(&format!("episode:{key}:"))
                    })
            }
        }
    }

    fn insert_active(&self, key: String, run: Arc<ActiveRun>) -> bool {
        let mut active = self.active.lock().unwrap();
        if active.contains_key(&key) {
            return false;
        }
        active.insert(key, run);
        true
    }

    fn remove_active(&self, key: &str, run: &Arc<ActiveRun>) {
        let mut active = self.active.lock().unwrap();
        if active
            .get(key)
            .is_some_and(|current| Arc::ptr_eq(current, run))
        {
            active.remove(key);
        }
    }

    fn cancel_key(&self, key: &str) {
        let run = self.active.lock().unwrap().get(key).cloned();
        if let Some(run) = run {
            run.cancel();
        }
    }

    pub fn cancel(&self, profile_id: Option<&Uuid>) {
        let keys: Vec<String> = match profile_id {
            Some(id) => {
                let judge_prefix = format!("judge:{id}:");
                let episode_prefix = format!("episode:{id}:");
                let mut keys = vec![id.to_string()];
                let mut scoped: Vec<String> = self
                    .active
                    .lock()
                    .unwrap()
                    .keys()
                    .filter(|key| {
                        key.starts_with(&judge_prefix)
                            || key.starts_with(&episode_prefix)
                    })
                    .cloned()
                    .collect();
                keys.append(&mut scoped);
                keys
            }
            None => self.active.lock().unwrap().keys().cloned().collect(),
        };
        for key in keys {
            self.cancel_key(&key);
        }
    }

    pub fn cancel_episode(&self, episode_id: &Uuid) {
        // Collect first: cancel_key locks the same map, so the guard must be
        // dropped before killing.
        let key = self
            .active
            .lock()
            .unwrap()
            .keys()
            .find(|key| key.ends_with(&format!(":{episode_id}")))
            .cloned();
        if let Some(key) = key {
            self.cancel_key(&key);
        }
    }

    pub fn generate(
        &self,
        store: &Store,
        profile_id: &Uuid,
        prompt: &str,
    ) -> Result<RunRecord, String> {
        let key = profile_id.to_string();
        let run = Arc::new(ActiveRun::new());
        if !self.insert_active(key.clone(), run.clone()) {
            return Err(
                "A generation is already running for this profile".into()
            );
        }
        let outcome = store
            .credentials(profile_id)
            .map_err(|e| e.to_string())
            .and_then(|(profile, api_key)| {
                run_once(
                    &self.spec, &profile, &api_key, prompt, None, None, &run,
                )
            });
        self.remove_active(&key, &run);
        outcome
    }

    pub fn run_episode(
        &self,
        store: &Store,
        profile_id: &Uuid,
        prompt: &str,
        max_rounds: u32,
        animate: bool,
        emit: &dyn Fn(EpisodeProgressEvent),
    ) -> Result<Episode, String> {
        let episode_id = Uuid::new_v4();
        let key = format!("episode:{profile_id}:{episode_id}");
        let run = Arc::new(ActiveRun::new());
        if !self.insert_active(key.clone(), run.clone()) {
            return Err(
                "A generation is already running for this profile".into()
            );
        }
        let result = self.episode_loop(
            store, profile_id, prompt, max_rounds, animate, episode_id, &run,
            emit,
        );
        self.remove_active(&key, &run);
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn episode_loop(
        &self,
        store: &Store,
        profile_id: &Uuid,
        prompt: &str,
        max_rounds: u32,
        animate: bool,
        episode_id: Uuid,
        run: &Arc<ActiveRun>,
        emit: &dyn Fn(EpisodeProgressEvent),
    ) -> Result<Episode, String> {
        let (profile, api_key) =
            store.credentials(profile_id).map_err(|e| e.to_string())?;
        let brief = if animate {
            format!("{prompt}\n{ANIMATION_HINT}")
        } else {
            prompt.to_owned()
        };
        let mut episode = Episode {
            id: episode_id,
            profile_id: profile.id,
            profile_name: profile.name.clone(),
            model_id: profile.model_id.clone(),
            prompt: prompt.to_owned(),
            prompt_hash: prompt_hash(prompt),
            max_rounds,
            animate,
            status: "running".to_owned(),
            round_run_ids: Vec::new(),
            error_message: None,
            created_at: now_iso(),
            updated_at: now_iso(),
        };
        store.save_episode(&episode).map_err(|e| e.to_string())?;
        emit(EpisodeProgressEvent {
            episode_id,
            round_index: 0,
            max_rounds,
            status: "running".to_owned(),
            run_id: None,
            run_status: None,
        });
        let outcome = episode_loop(
            max_rounds,
            &brief,
            || run.is_cancelled(),
            |round_prompt, round_index| {
                run_once(
                    &self.spec,
                    &profile,
                    &api_key,
                    round_prompt,
                    Some(episode_id),
                    Some(round_index),
                    run,
                )
            },
            |round_index, record| {
                // A persistence failure aborts the episode: the run id must
                // never be published without its body on disk.
                store.save_run(record).map_err(|e| e.to_string())?;
                store
                    .append_episode_round(&episode_id, &record.meta.id)
                    .map_err(|e| e.to_string())?;
                emit(EpisodeProgressEvent {
                    episode_id,
                    round_index,
                    max_rounds,
                    status: "running".to_owned(),
                    run_id: Some(record.meta.id),
                    run_status: Some(record.meta.status.clone()),
                });
                Ok(())
            },
        );
        let (status, error_message) = match outcome {
            Ok((status, round_run_ids)) => {
                episode.round_run_ids = round_run_ids;
                (status, None)
            }
            // Persist what landed, then fail the command; no further paid
            // rounds and no pretend-success episode.
            Err(error) => ("failed".to_owned(), Some(error)),
        };
        episode.status = status.clone();
        episode.error_message = error_message.clone();
        episode.updated_at = now_iso();
        let episode =
            store.finish_episode(&episode).map_err(|e| e.to_string())?;
        emit(EpisodeProgressEvent {
            episode_id,
            round_index: episode.round_run_ids.len() as u32,
            max_rounds,
            status,
            run_id: None,
            run_status: None,
        });
        match error_message {
            Some(error) => Err(error),
            None => Ok(episode),
        }
    }

    pub fn judge(
        &self,
        store: &Store,
        run_id: &Uuid,
        judge_profile_id: &Uuid,
    ) -> Result<JudgeScore, String> {
        let key = format!("judge:{judge_profile_id}:{run_id}");
        let run = Arc::new(ActiveRun::new());
        if !self.insert_active(key.clone(), run.clone()) {
            return Err(
                "A judge call is already running for this profile".into()
            );
        }
        let result =
            run_judge(&self.spec, store, run_id, judge_profile_id, &run);
        self.remove_active(&key, &run);
        result
    }
}

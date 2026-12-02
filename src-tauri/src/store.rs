use crate::credentials::CredentialBackend;
use crate::models::{
    AppStateDto, Baselines, Episode, EpisodeIndex, JudgeIndex, JudgeScore,
    ModelProfile, RunIndex, RunMetadata, RunRecord, Settings, StoredProfile,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

// File-backed store with atomic writes and serialized mutations, ported from
// the Electron Store. JSON shapes are unchanged, so existing history,
// settings, baselines, episodes and judge scores all load as before.

const MAX_READ_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, StoreError>;

fn other(message: impl Into<String>) -> StoreError {
    StoreError::Other(message.into())
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn prompt_hash(prompt: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(prompt);
    format!("{:x}", hash.finalize())
}

pub struct Store {
    root: PathBuf,
    write_lock: Mutex<()>,
    credentials: Arc<dyn CredentialBackend>,
}

impl Store {
    pub fn new(root: PathBuf, credentials: Arc<dyn CredentialBackend>) -> Self {
        Self {
            root,
            write_lock: Mutex::new(()),
            credentials,
        }
    }

    pub fn initialize(&self) -> Result<()> {
        fs::create_dir_all(self.root.join("history")).map_err(io_err)?;
        Ok(())
    }

    // Keep the Electron userData layout so existing installs keep their
    // history, settings and baselines in place.
    pub fn legacy_user_data_dir() -> PathBuf {
        #[cfg(target_os = "macos")]
        {
            return home_dir().join("Library/Application Support/inkdrift");
        }
        #[cfg(target_os = "windows")]
        {
            return std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(home_dir)
                .join("inkdrift");
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            return std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home_dir().join(".config"))
                .join("inkdrift");
        }
        #[allow(unreachable_code)]
        home_dir().join(".inkdrift")
    }

    fn read_json<T: DeserializeOwned>(
        &self,
        relative: &str,
        fallback: T,
    ) -> Result<T> {
        let path = self.root.join(relative);
        match fs::read(&path) {
            Ok(bytes) => {
                if bytes.len() as u64 > MAX_READ_BYTES {
                    return Err(other(format!("{relative} is too large")));
                }
                serde_json::from_slice(&bytes).map_err(|error| {
                    other(format!("{relative} is not valid: {error}"))
                })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(fallback)
            }
            Err(error) => Err(io_err(error)),
        }
    }

    fn write_json<T: Serialize>(
        &self,
        relative: &str,
        value: &T,
    ) -> Result<()> {
        let path = self.root.join(relative);
        let bytes = serde_json::to_vec_pretty(value).map_err(|error| {
            other(format!("cannot serialize {relative}: {error}"))
        })?;
        atomic_write(&path, &bytes)
    }

    fn mutate<T>(&self, action: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
        let _guard = self.write_lock.lock().unwrap();
        action(self)
    }

    fn settings(&self) -> Result<Settings> {
        self.read_json(
            "settings.json",
            Settings {
                version: 1,
                active_profile_id: None,
                judge_profile_id: None,
                prompt: DEFAULT_PROMPT.to_owned(),
                profiles: Vec::new(),
            },
        )
    }

    fn episodes(&self) -> Result<EpisodeIndex> {
        self.read_json(
            "episodes.json",
            EpisodeIndex {
                version: 1,
                episodes: Vec::new(),
            },
        )
    }

    fn public_profile(stored: &StoredProfile) -> ModelProfile {
        let mut profile = stored.profile.clone();
        if stored.encrypted_key.is_some() {
            // Electron safeStorage blob: not migratable, needs re-entry.
            profile.has_api_key = false;
            profile.legacy_key = true;
        }
        profile
    }

    pub fn get_state(&self) -> Result<AppStateDto> {
        let settings = self.settings()?;
        let index: RunIndex = self.read_json(
            "history/index.json",
            RunIndex {
                version: 1,
                runs: Vec::new(),
            },
        )?;
        let episode_index = self.episodes()?;
        Ok(AppStateDto {
            profiles: settings
                .profiles
                .iter()
                .map(Self::public_profile)
                .collect(),
            active_profile_id: settings.active_profile_id,
            judge_profile_id: settings.judge_profile_id,
            prompt: settings.prompt,
            runs: index.runs,
            episodes: episode_index.episodes,
        })
    }

    pub fn save_profile(
        &self,
        input: &crate::validate::ProfileInput,
    ) -> Result<Vec<ModelProfile>> {
        self.mutate(|store| {
            let mut settings = store.settings()?;
            let existing = settings
                .profiles
                .iter()
                .find(|profile| profile.profile.id == input.id)
                .cloned();
            // The UI submits an empty key field on edits; blank means "no
            // new key", never "overwrite with nothing".
            let new_key = input
                .api_key
                .as_deref()
                .map(str::trim)
                .filter(|key| !key.is_empty());
            let mut key_copied = false;
            if let Some(key) = new_key {
                self.credentials
                    .store(&input.id, key)
                    .map_err(|error| other(error.to_string()))?;
            } else if existing.is_none() {
                // A new profile needs a key: a fresh one or a fork source.
                let fork_from = input
                    .fork_from_id
                    .ok_or_else(|| other("API key is required"))?;
                let key = self.credentials.read(&fork_from).map_err(|_| {
                    other("The profile to copy from has no stored API key")
                })?;
                self.credentials
                    .store(&input.id, &key)
                    .map_err(|error| other(error.to_string()))?;
                key_copied = true;
            }
            let profile = ModelProfile {
                id: input.id,
                name: input.name.clone(),
                provider_type: input.provider_type.clone(),
                base_url: input.base_url.clone(),
                api_route: input.api_route.clone(),
                model_id: input.model_id.clone(),
                timeout_ms: input.timeout_ms,
                max_output_tokens: input.max_output_tokens,
                temperature: input.temperature,
                top_p: input.top_p,
                top_k: input.top_k,
                reasoning_effort: input.reasoning_effort.clone(),
                anthropic_thinking: input.anthropic_thinking.clone(),
                thinking_budget_tokens: input.thinking_budget_tokens,
                extra_body: input
                    .extra_body
                    .as_ref()
                    .and_then(|body| body.as_object().cloned()),
                // A stored key claim only counts if the keychain really
                // holds the key; a freshly provided or copied key was just
                // stored.
                has_api_key: new_key.is_some()
                    || key_copied
                    || (existing
                        .as_ref()
                        .is_some_and(|stored| stored.profile.has_api_key)
                        && self.credentials.read(&input.id).is_ok()),
                legacy_key: false,
            };
            // A legacy safeStorage blob survives edits that do not touch
            // the key; providing a new key moves storage to the keychain,
            // so the stale blob is dropped.
            let encrypted_key = if new_key.is_some() {
                None
            } else {
                existing.and_then(|stored| stored.encrypted_key)
            };
            let stored = StoredProfile {
                profile,
                encrypted_key,
            };
            let mut profiles: Vec<StoredProfile> = settings
                .profiles
                .iter()
                .filter(|candidate| candidate.profile.id != input.id)
                .cloned()
                .collect();
            profiles.push(stored);
            settings.profiles = profiles;
            store.write_json("settings.json", &settings)?;
            Ok(settings.profiles.iter().map(Self::public_profile).collect())
        })
    }

    pub fn delete_profile(
        &self,
        profile_id: &Uuid,
    ) -> Result<Vec<ModelProfile>> {
        self.mutate(|store| {
            let mut settings = store.settings()?;
            let before = settings.profiles.len();
            settings
                .profiles
                .retain(|profile| profile.profile.id != *profile_id);
            if settings.profiles.len() == before {
                return Err(other("Model profile not found"));
            }
            self.credentials
                .delete(profile_id)
                .map_err(|error| other(error.to_string()))?;
            if settings.active_profile_id == Some(*profile_id) {
                settings.active_profile_id = None;
            }
            if settings.judge_profile_id == Some(*profile_id) {
                settings.judge_profile_id = None;
            }
            store.write_json("settings.json", &settings)?;
            Ok(settings.profiles.iter().map(Self::public_profile).collect())
        })
    }

    pub fn set_active_profile(&self, profile_id: &Uuid) -> Result<()> {
        self.mutate(|store| {
            let mut settings = store.settings()?;
            if !settings
                .profiles
                .iter()
                .any(|profile| profile.profile.id == *profile_id)
            {
                return Err(other("Model profile not found"));
            }
            settings.active_profile_id = Some(*profile_id);
            store.write_json("settings.json", &settings)
        })
    }

    pub fn set_judge_profile(&self, profile_id: Option<Uuid>) -> Result<()> {
        self.mutate(|store| {
            let mut settings = store.settings()?;
            if let Some(id) = profile_id {
                if !settings
                    .profiles
                    .iter()
                    .any(|profile| profile.profile.id == id)
                {
                    return Err(other("Model profile not found"));
                }
            }
            settings.judge_profile_id = profile_id;
            store.write_json("settings.json", &settings)
        })
    }

    pub fn set_prompt(&self, prompt: &str) -> Result<()> {
        self.mutate(|store| {
            let mut settings = store.settings()?;
            settings.prompt = prompt.to_owned();
            store.write_json("settings.json", &settings)
        })
    }

    pub fn profile(&self, profile_id: &Uuid) -> Result<ModelProfile> {
        let settings = self.settings()?;
        settings
            .profiles
            .iter()
            .find(|profile| profile.profile.id == *profile_id)
            .map(Self::public_profile)
            .ok_or_else(|| other("Model profile not found"))
    }

    pub fn credentials(
        &self,
        profile_id: &Uuid,
    ) -> Result<(ModelProfile, String)> {
        let profile = self.profile(profile_id)?;
        let api_key = self
            .credentials
            .read(profile_id)
            .map_err(|error| other(error.to_string()))?;
        Ok((profile, api_key))
    }

    fn run_path(&self, run_id: &Uuid, extension: &str) -> PathBuf {
        self.root
            .join("history")
            .join(format!("{run_id}.{extension}"))
    }

    pub fn save_run(&self, record: &RunRecord) -> Result<()> {
        self.mutate(|store| {
            let index: RunIndex = store.read_json(
                "history/index.json",
                RunIndex {
                    version: 1,
                    runs: Vec::new(),
                },
            )?;
            // Electron on-disk layout: metadata-only JSON, raw response in
            // .txt, sanitized SVG in .svg. The body files land before the
            // index entry, so the index never points at a missing record.
            store.write_json(
                &format!("history/{}.json", record.meta.id),
                &record.meta,
            )?;
            if !record.raw_response.is_empty() {
                atomic_write(
                    &store.run_path(&record.meta.id, "txt"),
                    record.raw_response.as_bytes(),
                )?;
            }
            if record.meta.has_svg {
                if let Some(svg) = &record.svg {
                    atomic_write(
                        &store.run_path(&record.meta.id, "svg"),
                        svg.as_bytes(),
                    )?;
                }
            }
            let runs: Vec<RunMetadata> = index
                .runs
                .iter()
                .filter(|run| run.id != record.meta.id)
                .cloned()
                .collect();
            let mut runs = runs;
            runs.insert(0, record.meta.clone());
            store.write_json(
                "history/index.json",
                &RunIndex { version: 1, runs },
            )?;
            Ok(())
        })
    }

    pub fn get_run(&self, run_id: &Uuid) -> Result<RunRecord> {
        let path = self.run_path(run_id, "json");
        let bytes = fs::read(&path).map_err(|_| other("Run not found"))?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| other("Run data is not valid"))?;
        // A short-lived Tauri build wrapped metadata in {"record": ...};
        // never trust raw/svg from JSON — they live in .txt/.svg.
        let metadata = value.get("record").cloned().unwrap_or(value);
        let meta: RunMetadata = serde_json::from_value(metadata)
            .map_err(|_| other("Run data is not valid"))?;
        let raw_response =
            self.read_sidecar(run_id, "txt")?.unwrap_or_default();
        let svg = if meta.has_svg {
            self.read_sidecar(run_id, "svg")?
        } else {
            None
        };
        Ok(RunRecord {
            meta,
            raw_response,
            svg,
        })
    }

    fn read_sidecar(
        &self,
        run_id: &Uuid,
        extension: &str,
    ) -> Result<Option<String>> {
        match fs::read_to_string(self.run_path(run_id, extension)) {
            Ok(content) => Ok(Some(content)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(None)
            }
            Err(error) => Err(io_err(error)),
        }
    }

    pub fn get_run_svg(&self, run_id: &Uuid) -> Result<Option<String>> {
        let path = self.run_path(run_id, "svg");
        match fs::read_to_string(&path) {
            Ok(svg) => Ok(Some(svg)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(None)
            }
            Err(error) => Err(io_err(error)),
        }
    }

    pub fn delete_run(&self, run_id: &Uuid) -> Result<()> {
        self.mutate(|store| {
            let index: RunIndex = store.read_json(
                "history/index.json",
                RunIndex {
                    version: 1,
                    runs: Vec::new(),
                },
            )?;
            let runs: Vec<RunMetadata> = index
                .runs
                .iter()
                .filter(|run| run.id != *run_id)
                .cloned()
                .collect();
            store.write_json(
                "history/index.json",
                &RunIndex { version: 1, runs },
            )?;
            for extension in ["txt", "svg", "json"] {
                let _ = fs::remove_file(store.run_path(run_id, extension));
            }
            let judges: JudgeIndex = store.read_json(
                "judges.json",
                JudgeIndex {
                    version: 1,
                    scores: Vec::new(),
                },
            )?;
            if judges.scores.iter().any(|score| score.run_id == *run_id) {
                let scores: Vec<JudgeScore> = judges
                    .scores
                    .iter()
                    .filter(|score| score.run_id != *run_id)
                    .cloned()
                    .collect();
                store.write_json(
                    "judges.json",
                    &JudgeIndex { version: 1, scores },
                )?;
            }
            let episode_index = store.episodes()?;
            if episode_index
                .episodes
                .iter()
                .any(|episode| episode.round_run_ids.contains(run_id))
            {
                let episodes: Vec<Episode> = episode_index
                    .episodes
                    .iter()
                    .map(|episode| {
                        if episode.round_run_ids.contains(run_id) {
                            let mut updated = episode.clone();
                            updated.round_run_ids = episode
                                .round_run_ids
                                .iter()
                                .copied()
                                .filter(|id| id != run_id)
                                .collect();
                            updated.updated_at = now_iso();
                            updated
                        } else {
                            episode.clone()
                        }
                    })
                    .collect();
                store.write_json(
                    "episodes.json",
                    &EpisodeIndex {
                        version: 1,
                        episodes,
                    },
                )?;
            }
            Ok(())
        })
    }

    pub fn get_baseline(
        &self,
        profile_id: &Uuid,
        prompt: &str,
    ) -> Result<Option<RunRecord>> {
        let baselines: Baselines = self.read_json(
            "baselines.json",
            Baselines {
                version: 1,
                entries: std::collections::HashMap::new(),
            },
        )?;
        let key = format!("{profile_id}:{}", prompt_hash(prompt));
        match baselines.entries.get(&key) {
            Some(run_id) => self.get_run(run_id).map(Some).or(Ok(None)),
            None => Ok(None),
        }
    }

    pub fn set_baseline(&self, run_id: &Uuid) -> Result<()> {
        self.mutate(|store| {
            let run = store.get_run(run_id)?;
            let mut baselines: Baselines = store.read_json(
                "baselines.json",
                Baselines {
                    version: 1,
                    entries: std::collections::HashMap::new(),
                },
            )?;
            let key =
                format!("{}:{}", run.meta.profile_id, run.meta.prompt_hash);
            baselines.entries.insert(key, *run_id);
            store.write_json("baselines.json", &baselines)
        })
    }

    pub fn save_episode(&self, episode: &Episode) -> Result<()> {
        self.mutate(|store| {
            let index = store.episodes()?;
            let mut episodes: Vec<Episode> = index
                .episodes
                .iter()
                .filter(|candidate| candidate.id != episode.id)
                .cloned()
                .collect();
            episodes.insert(0, episode.clone());
            store.write_json(
                "episodes.json",
                &EpisodeIndex {
                    version: 1,
                    episodes,
                },
            )
        })
    }

    // Appends one finished round immediately, so a crash mid-episode never
    // loses references to completed rounds.
    pub fn append_episode_round(
        &self,
        episode_id: &Uuid,
        run_id: &Uuid,
    ) -> Result<()> {
        self.mutate(|store| {
            let index = store.episodes()?;
            let episodes: Vec<Episode> = index
                .episodes
                .iter()
                .map(|episode| {
                    if episode.id == *episode_id
                        && !episode.round_run_ids.contains(run_id)
                    {
                        let mut updated = episode.clone();
                        updated.round_run_ids.push(*run_id);
                        updated.updated_at = now_iso();
                        updated
                    } else {
                        episode.clone()
                    }
                })
                .collect();
            store.write_json(
                "episodes.json",
                &EpisodeIndex {
                    version: 1,
                    episodes,
                },
            )
        })
    }

    // Final status update for a finished episode. The on-disk round list is
    // authoritative: delete_run may have dropped references mid-run, and a
    // full overwrite with the runner's in-memory Vec would resurrect them.
    pub fn finish_episode(&self, episode: &Episode) -> Result<Episode> {
        self.mutate(|store| {
            let index = store.episodes()?;
            let Some(disk) = index
                .episodes
                .iter()
                .find(|candidate| candidate.id == episode.id)
            else {
                // The episode itself was deleted mid-run; do not resurrect it.
                return Ok(episode.clone());
            };
            let mut updated = disk.clone();
            updated.status = episode.status.clone();
            updated.error_message = episode.error_message.clone();
            updated.updated_at = episode.updated_at.clone();
            let episodes: Vec<Episode> = index
                .episodes
                .iter()
                .map(|candidate| {
                    if candidate.id == episode.id {
                        updated.clone()
                    } else {
                        candidate.clone()
                    }
                })
                .collect();
            store.write_json(
                "episodes.json",
                &EpisodeIndex {
                    version: 1,
                    episodes,
                },
            )?;
            Ok(updated)
        })
    }

    pub fn mark_running_episodes_interrupted(&self) -> Result<usize> {
        self.mutate(|store| {
            let index = store.episodes()?;
            let interrupted = index
                .episodes
                .iter()
                .filter(|episode| episode.status == "running")
                .count();
            if interrupted == 0 {
                return Ok(0);
            }
            let now = now_iso();
            let episodes: Vec<Episode> = index
                .episodes
                .iter()
                .map(|episode| {
                    if episode.status == "running" {
                        let mut updated = episode.clone();
                        updated.status = "interrupted".to_owned();
                        updated.updated_at = now.clone();
                        updated
                    } else {
                        episode.clone()
                    }
                })
                .collect();
            store.write_json(
                "episodes.json",
                &EpisodeIndex {
                    version: 1,
                    episodes,
                },
            )?;
            Ok(interrupted)
        })
    }

    pub fn add_judge_score(&self, score: &JudgeScore) -> Result<()> {
        self.mutate(|store| {
            let index: JudgeIndex = store.read_json(
                "judges.json",
                JudgeIndex {
                    version: 1,
                    scores: Vec::new(),
                },
            )?;
            let mut scores = index.scores;
            scores.push(score.clone());
            store.write_json("judges.json", &JudgeIndex { version: 1, scores })
        })
    }

    pub fn get_scores(&self, run_id: &Uuid) -> Result<Vec<JudgeScore>> {
        let index: JudgeIndex = self.read_json(
            "judges.json",
            JudgeIndex {
                version: 1,
                scores: Vec::new(),
            },
        )?;
        Ok(index
            .scores
            .iter()
            .filter(|score| score.run_id == *run_id)
            .cloned()
            .collect())
    }
}

pub const DEFAULT_PROMPT: &str = "Generate an SVG of Charmander riding a bicycle. Return only the SVG code, without Markdown fences or explanation.";

#[cfg(test)]
#[path = "store_tests.rs"]
mod store_tests;

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn io_err(error: std::io::Error) -> StoreError {
    other(error.to_string())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or_else(|| other("invalid path"))?;
    fs::create_dir_all(parent).map_err(io_err)?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| other("invalid file name"))?;
    let temporary = parent.join(format!(".{file_name}.tmp-{}", Uuid::new_v4()));
    fs::write(&temporary, bytes).map_err(io_err)?;
    fs::rename(&temporary, path).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        io_err(error)
    })
}

use serde::{Deserialize, Serialize};
use uuid::Uuid;

// JSON shapes mirror the TypeScript schemas exactly (camelCase on the wire,
// optional fields omitted the same way zod + JSON.stringify produced them).

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelProfile {
    pub id: Uuid,
    pub name: String,
    pub provider_type: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_route: Option<String>,
    pub model_id: String,
    pub timeout_ms: u64,
    pub max_output_tokens: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anthropic_thinking: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_budget_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_body: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(default)]
    pub has_api_key: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub legacy_key: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredProfile {
    #[serde(flatten)]
    pub profile: ModelProfile,
    /// Electron safeStorage blob from an old install. Kept only when it was
    /// already there; never decrypted, never written for new profiles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encrypted_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub version: u32,
    pub active_profile_id: Option<Uuid>,
    #[serde(default)]
    pub judge_profile_id: Option<Uuid>,
    pub prompt: String,
    pub profiles: Vec<StoredProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenUsage {
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunMetadata {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub profile_name: String,
    pub model_id: String,
    pub prompt: String,
    pub prompt_hash: String,
    pub created_at: String,
    pub duration_ms: u64,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub finish_reason: Option<String>,
    pub usage: TokenUsage,
    pub has_svg: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round_index: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRecord {
    #[serde(flatten)]
    pub meta: RunMetadata,
    pub raw_response: String,
    pub svg: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RunIndex {
    pub version: u32,
    pub runs: Vec<RunMetadata>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Baselines {
    pub version: u32,
    pub entries: std::collections::HashMap<String, Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Episode {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub profile_name: String,
    pub model_id: String,
    pub prompt: String,
    pub prompt_hash: String,
    pub max_rounds: u32,
    pub animate: bool,
    pub status: String,
    pub round_run_ids: Vec<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EpisodeIndex {
    pub version: u32,
    pub episodes: Vec<Episode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgeDimensions {
    pub composition: i32,
    pub expressiveness: i32,
    pub technical_quality: i32,
    pub prompt_adherence: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgeScore {
    pub id: Uuid,
    pub run_id: Uuid,
    pub judge_profile_id: Uuid,
    pub judge_profile_name: String,
    pub judge_model_id: String,
    pub self_judge: bool,
    pub status: String,
    #[serde(default)]
    pub dimensions: Option<JudgeDimensions>,
    pub overall: Option<f64>,
    pub critique: Option<String>,
    pub raw_response: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub judge_prompt_version: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct JudgeIndex {
    pub version: u32,
    pub scores: Vec<JudgeScore>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateDto {
    pub profiles: Vec<ModelProfile>,
    pub active_profile_id: Option<Uuid>,
    pub judge_profile_id: Option<Uuid>,
    pub prompt: String,
    pub runs: Vec<RunMetadata>,
    pub episodes: Vec<Episode>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeProgressEvent {
    pub episode_id: Uuid,
    pub round_index: u32,
    pub max_rounds: u32,
    pub status: String,
    pub run_id: Option<Uuid>,
    pub run_status: Option<String>,
}

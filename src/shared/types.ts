export const DEFAULT_PROMPT = 'Generate an SVG of Charmander riding a bicycle. Return only the SVG code, without Markdown fences or explanation.'

export const DEFAULT_EPISODE_PROMPT = [
  'Create a polished, self-contained animated SVG scene of a Charmander riding a bicycle across a sunset desert road.',
  'Composition: strong focal point on the rider, clear foreground/midground/background layers, balanced use of the viewBox.',
  'Craft: smooth gradients, expressive pose, deliberate palette, crisp shapes. Use SMIL animation (animate/animateTransform) for the wheel spin, pedaling, and drifting clouds.',
  'Return only the SVG code, without Markdown fences or explanation.',
].join(' ')

export type ProviderType = 'openai' | 'anthropic'
export type OpenAiApiRoute = 'auto' | 'chat_completions' | 'responses'
export type ReasoningEffort = 'none' | 'minimal' | 'low' | 'medium' | 'high' | 'xhigh'
export type AnthropicThinkingMode = 'default' | 'enabled' | 'disabled'

export type ModelProfile = {
  id: string
  name: string
  providerType: ProviderType
  apiRoute?: OpenAiApiRoute
  baseUrl: string
  modelId: string
  timeoutMs: number
  maxOutputTokens: number
  temperature?: number
  topP?: number
  topK?: number
  reasoningEffort?: ReasoningEffort
  anthropicThinking?: AnthropicThinkingMode
  thinkingBudgetTokens?: number
  extraBody?: Record<string, unknown>
  hasApiKey: boolean
  /** Electron safeStorage blob: not migratable, re-enter the key once. */
  legacyKey?: boolean
}

export type ProfileInput = Omit<ModelProfile, 'hasApiKey'> & {
  apiKey?: string
  forkFromId?: string
}

export type TokenUsage = {
  inputTokens: number | null
  outputTokens: number | null
}

export type RunStatus = 'succeeded' | 'failed' | 'cancelled'
export type RunErrorCode = 'invalid-input' | 'invalid-svg' | 'timeout' | 'provider-error' | 'worker-error' | 'cancelled'

export type RunMetadata = {
  id: string
  profileId: string
  profileName: string
  modelId: string
  prompt: string
  promptHash: string
  createdAt: string
  durationMs: number
  status: RunStatus
  errorCode?: RunErrorCode
  errorMessage?: string
  finishReason: string | null
  usage: TokenUsage
  hasSvg: boolean
  episodeId?: string | null
  roundIndex?: number | null
}

export type EpisodeStatus =
  | 'running'
  | 'succeeded'
  | 'failed'
  | 'cancelled'
  | 'interrupted'

export type Episode = {
  id: string
  profileId: string
  profileName: string
  modelId: string
  prompt: string
  promptHash: string
  maxRounds: number
  animate: boolean
  status: EpisodeStatus
  roundRunIds: string[]
  errorMessage?: string
  createdAt: string
  updatedAt: string
}

export type JudgeDimensions = {
  composition: number
  expressiveness: number
  technicalQuality: number
  promptAdherence: number
}

export type JudgeScore = {
  id: string
  runId: string
  judgeProfileId: string
  judgeProfileName: string
  judgeModelId: string
  selfJudge: boolean
  status: 'succeeded' | 'failed'
  dimensions?: JudgeDimensions | null
  overall: number | null
  critique: string | null
  rawResponse: string
  errorMessage?: string
  judgePromptVersion: string
  createdAt: string
}

export type EpisodeProgressEvent = {
  episodeId: string
  roundIndex: number
  maxRounds: number
  status: EpisodeStatus
  runId: string | null
  runStatus: RunStatus | null
}

export type RunRecord = RunMetadata & {
  rawResponse: string
  svg: string | null
}

export type AppState = {
  profiles: ModelProfile[]
  activeProfileId: string | null
  judgeProfileId: string | null
  prompt: string
  runs: RunMetadata[]
  episodes: Episode[]
}

export function toRunMetadata(record: RunRecord): RunMetadata {
  const value: Partial<RunRecord> = { ...record }
  delete value.rawResponse
  delete value.svg
  return value as RunMetadata
}

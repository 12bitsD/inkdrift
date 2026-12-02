import type {
  AppState,
  Episode,
  EpisodeProgressEvent,
  JudgeScore,
  ModelProfile,
  ProfileInput,
  RunRecord,
} from './types'

export type InkdriftApi = {
  getState: () => Promise<AppState>
  saveProfile: (input: ProfileInput) => Promise<ModelProfile[]>
  deleteProfile: (profileId: string) => Promise<ModelProfile[]>
  setActiveProfile: (profileId: string) => Promise<void>
  setPrompt: (prompt: string) => Promise<void>
  generate: (profileId: string, prompt: string) => Promise<RunRecord>
  cancelGeneration: (profileId: string) => Promise<void>
  runEpisode: (
    profileId: string,
    prompt: string,
    maxRounds: number,
    animate: boolean,
  ) => Promise<Episode>
  cancelEpisode: (episodeId: string) => Promise<void>
  getRun: (runId: string) => Promise<RunRecord>
  getRunSvg: (runId: string) => Promise<string | null>
  copyRun: (runId: string) => Promise<void>
  deleteRun: (runId: string) => Promise<void>
  getBaseline: (profileId: string, prompt: string) => Promise<RunRecord | null>
  setBaseline: (runId: string) => Promise<void>
  setJudgeProfile: (profileId: string | null) => Promise<void>
  scoreRun: (runId: string, judgeProfileId: string) => Promise<JudgeScore>
  getScores: (runId: string) => Promise<JudgeScore[]>
  onEpisodeProgress: (
    listener: (event: EpisodeProgressEvent) => void,
  ) => () => void
}

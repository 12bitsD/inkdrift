import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { InkdriftApi } from '../shared/api'
import type { EpisodeProgressEvent } from '../shared/types'

// Tauri adapter: keeps the window.inkdrift API semantics the UI was written
// against, backed by Rust commands instead of Electron IPC.
export const inkdrift: InkdriftApi = {
  getState: () => invoke('get_state'),
  saveProfile: input => invoke('save_profile', { input }),
  deleteProfile: profileId => invoke('delete_profile', { profileId }),
  setActiveProfile: profileId => invoke('set_active_profile', { profileId }),
  setPrompt: prompt => invoke('set_prompt', { prompt }),
  generate: (profileId, prompt) => invoke('generate', { profileId, prompt }),
  cancelGeneration: profileId => invoke('cancel_generation', { profileId }),
  runEpisode: (profileId, prompt, maxRounds, animate) => (
    invoke('run_episode', { profileId, prompt, maxRounds, animate })
  ),
  cancelEpisode: episodeId => invoke('cancel_episode', { episodeId }),
  getRun: runId => invoke('get_run', { runId }),
  getRunSvg: runId => invoke('get_run_svg', { runId }),
  copyRun: runId => invoke('copy_run', { runId }),
  deleteRun: runId => invoke('delete_run', { runId }),
  getBaseline: (profileId, prompt) => (
    invoke('get_baseline', { profileId, prompt })
  ),
  setBaseline: runId => invoke('set_baseline', { runId }),
  setJudgeProfile: profileId => invoke('set_judge_profile', { profileId }),
  scoreRun: (runId, judgeProfileId) => (
    invoke('score_run', { runId, judgeProfileId })
  ),
  getScores: runId => invoke('get_scores', { runId }),
  onEpisodeProgress: listener => {
    let unlisten: (() => void) | undefined
    void listen<EpisodeProgressEvent>('episode-progress', event => {
      listener(event.payload)
    }).then(dispose => {
      unlisten = dispose
    })
    return () => {
      unlisten?.()
    }
  },
}

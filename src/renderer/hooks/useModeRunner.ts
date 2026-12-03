import { useCallback, useState } from 'react'
import { episodeReadiness, type GenerationMode } from '../../shared/mode'
import type { ModelProfile } from '../../shared/types'

type ModeRunnerInput = {
  activeProfile?: ModelProfile
  prompt: string
  episodeBusy: boolean
  activeGenerationCount: number
  isDeleting: () => boolean
  generate: () => Promise<void>
  runEpisode: (
    profile: ModelProfile | undefined,
    prompt: string,
    isDeleting: () => boolean,
  ) => Promise<void>
  setError: (message: string) => void
}

export function useModeRunner({
  activeProfile,
  prompt,
  episodeBusy,
  activeGenerationCount,
  isDeleting,
  generate,
  runEpisode,
  setError,
}: ModeRunnerInput) {
  const [mode, setMode] = useState<GenerationMode>('oneshot')
  const oneShotBusy = activeGenerationCount > 0
  const startEpisode = useCallback(async () => {
    if (oneShotBusy) {
      setError(
        'Cancel the running one-shot generation before starting an episode.',
      )
      return
    }
    await runEpisode(activeProfile, prompt, isDeleting)
  }, [oneShotBusy, activeProfile, prompt, isDeleting, runEpisode, setError])

  const runningCount = activeGenerationCount + (episodeBusy ? 1 : 0)
  const canRunEpisode = episodeReadiness({
    profile: activeProfile,
    brief: prompt,
    runningCount,
  }).state === 'ready'
  return {
    mode,
    setMode,
    startEpisode,
    canRunEpisode,
    primaryAction: mode === 'episode' ? startEpisode : generate,
  }
}

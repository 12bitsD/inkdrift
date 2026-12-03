import { useCallback, useEffect, useState } from 'react'
import {
  DEFAULT_EPISODE_ROUNDS,
  episodeStatusLabel,
} from '../../shared/episode'
import type {
  Episode,
  EpisodeProgressEvent,
  ModelProfile,
  RunMetadata,
} from '../../shared/types'
import { errorMessage } from '../../shared/errors'

type EpisodeRunner = {
  refreshRuns: (runs: RunMetadata[]) => void
  setError: (error: string) => void
  setNotice: (notice: string) => void
}

// Everything episode-shaped: the episode list, run settings, progress
// events, and the episode command pair. The progress listener also resyncs
// runs/episodes when an episode reaches a terminal state.
export function useEpisodeRunner({
  refreshRuns,
  setError,
  setNotice,
}: EpisodeRunner) {
  const [episodes, setEpisodes] = useState<Episode[]>([])
  const [rounds, setRounds] = useState(DEFAULT_EPISODE_ROUNDS)
  const [episodeAnimate, setEpisodeAnimate] = useState(false)
  const [episodeBusy, setEpisodeBusy] = useState(false)
  const [episodeProgress, setEpisodeProgress] = useState<
    EpisodeProgressEvent | null
  >(null)

  useEffect(
    () =>
      window.inkdrift.onEpisodeProgress(event => {
        setEpisodeProgress(event)
        if (event.status !== 'running') {
          setEpisodeBusy(false)
          void window.inkdrift
            .getState()
            .then(state => {
              refreshRuns(state.runs)
              setEpisodes(state.episodes)
            })
            .catch(() => {})
        }
      }),
    [refreshRuns],
  )

  const runEpisode = useCallback(
    async (
      profile: ModelProfile | undefined,
      prompt: string,
      isDeleting: () => boolean,
    ) => {
      if (!profile || !prompt.trim() || episodeBusy || isDeleting()) {
        return
      }
      const cleanPrompt = prompt.trim()
      setEpisodeBusy(true)
      setEpisodeProgress(null)
      setError('')
      setNotice('')
      try {
        const episode = await window.inkdrift.runEpisode(
          profile.id,
          cleanPrompt,
          rounds,
          episodeAnimate,
        )
        setEpisodes(previous => [
          episode,
          ...previous.filter(candidate => candidate.id !== episode.id),
        ])
        const state = await window.inkdrift.getState()
        refreshRuns(state.runs)
        setNotice(
          `Episode ${episodeStatusLabel(episode.status)}: ${String(episode.roundRunIds.length)} of ${String(episode.maxRounds)} rounds kept.`,
        )
      } catch (cause) {
        setError(errorMessage(cause, 'Episode failed'))
      } finally {
        setEpisodeBusy(false)
      }
    },
    [episodeAnimate, episodeBusy, refreshRuns, rounds, setError, setNotice],
  )

  const cancelEpisode = useCallback(() => {
    const episodeId = episodeProgress?.episodeId
    if (episodeId) {
      void window.inkdrift.cancelEpisode(episodeId)
    }
  }, [episodeProgress])

  return {
    episodes,
    setEpisodes,
    rounds,
    setRounds,
    episodeAnimate,
    setEpisodeAnimate,
    episodeBusy,
    episodeProgress,
    runEpisode,
    cancelEpisode,
  }
}

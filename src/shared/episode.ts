import type { EpisodeStatus, JudgeScore } from './types'

export const MIN_EPISODE_ROUNDS = 1
export const MAX_EPISODE_ROUNDS = 50
export const DEFAULT_EPISODE_ROUNDS = 50

export function clampEpisodeRounds(value: number): number {
  if (!Number.isFinite(value)) {
    return DEFAULT_EPISODE_ROUNDS
  }
  return Math.min(
    MAX_EPISODE_ROUNDS,
    Math.max(MIN_EPISODE_ROUNDS, Math.trunc(value)),
  )
}

export function episodeStatusLabel(status: EpisodeStatus): string {
  return status.charAt(0).toUpperCase() + status.slice(1)
}

export function latestSucceededScore(scores: JudgeScore[]): JudgeScore | null {
  const succeeded = scores.filter(score => score.status === 'succeeded')
  return succeeded.at(-1) ?? null
}

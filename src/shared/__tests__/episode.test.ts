import { describe, expect, it } from 'vitest'
import {
  clampEpisodeRounds,
  episodeStatusLabel,
  latestSucceededScore,
} from '../episode'
import type { JudgeScore } from '../types'

describe('clampEpisodeRounds', () => {
  it('clamps to 1..50 and defaults to 50', () => {
    expect(clampEpisodeRounds(0)).toBe(1)
    expect(clampEpisodeRounds(51)).toBe(50)
    expect(clampEpisodeRounds(Number.NaN)).toBe(50)
    expect(clampEpisodeRounds(7.9)).toBe(7)
  })
})

describe('episodeStatusLabel', () => {
  it('capitalizes the status', () => {
    expect(episodeStatusLabel('running')).toBe('Running')
    expect(episodeStatusLabel('succeeded')).toBe('Succeeded')
    expect(episodeStatusLabel('interrupted')).toBe('Interrupted')
  })
})

describe('latestSucceededScore', () => {
  const score = (id: string, status: JudgeScore['status']): JudgeScore => ({
    id,
    runId: 'run-1',
    judgeProfileId: 'profile-1',
    judgeProfileName: 'Judge',
    judgeModelId: 'gpt-5.5',
    selfJudge: false,
    status,
    dimensions: null,
    overall: null,
    critique: null,
    rawResponse: '{}',
    judgePromptVersion: 'judge-v1',
    createdAt: '2026-01-01T00:00:00.000Z',
  })

  it('picks the last succeeded score, ignoring failures', () => {
    expect(latestSucceededScore([
      score('a', 'succeeded'),
      score('b', 'failed'),
      score('c', 'succeeded'),
    ])?.id).toBe('c')
  })

  it('returns null when nothing succeeded', () => {
    expect(latestSucceededScore([score('a', 'failed')])).toBeNull()
    expect(latestSucceededScore([])).toBeNull()
  })
})

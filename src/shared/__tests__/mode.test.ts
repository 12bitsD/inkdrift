import { describe, expect, it } from 'vitest'
import { modeCopy } from '../mode'
import { DEFAULT_EPISODE_PROMPT, DEFAULT_PROMPT } from '../types'

describe('modeCopy', () => {
  it('uses the single-frame brief and Generate action in one-shot mode', () => {
    const copy = modeCopy('oneshot')
    expect(copy.starterPrompt).toBe(DEFAULT_PROMPT)
    expect(copy.runLabel).toBe('Generate')
    expect(copy.briefDescription).toContain('One-shot')
  })

  it('uses the episode starter brief and Run episode action', () => {
    const copy = modeCopy('episode')
    expect(copy.starterPrompt).toBe(DEFAULT_EPISODE_PROMPT)
    expect(copy.runLabel).toBe('Run episode')
    expect(copy.emptyDescription).toContain('round')
  })
})

import { describe, expect, it } from 'vitest'
import { compareProfileOptions, defaultCompareProfiles } from '../compare'
import type { ModelProfile } from '../types'

function profile(id: string, name: string, modelId: string): ModelProfile {
  return {
    id,
    name,
    providerType: 'openai',
    baseUrl: 'https://api.openai.com/v1',
    modelId,
    timeoutMs: 60_000,
    maxOutputTokens: 8192,
    hasApiKey: true,
  }
}

const PROFILES = [
  profile('a', 'K31官方', 'k3.1-pro'),
  profile('b', 'Step5', 'step-5'),
  profile('c', '1124大人', 'coding-model-pro-1124'),
]

describe('compareProfileOptions', () => {
  it('lists model profiles rather than individual history runs', () => {
    expect(compareProfileOptions(PROFILES)).toEqual([
      { id: 'a', label: 'K31官方 · k3.1-pro' },
      { id: 'b', label: 'Step5 · step-5' },
      { id: 'c', label: '1124大人 · coding-model-pro-1124' },
    ])
  })
})

describe('defaultCompareProfiles', () => {
  it('puts the active model on the right and another on the left', () => {
    expect(defaultCompareProfiles(PROFILES, 'b')).toEqual({
      left: 'a',
      right: 'b',
    })
  })

  it('handles empty profile lists', () => {
    expect(defaultCompareProfiles([], null)).toEqual({ left: '', right: '' })
  })
})

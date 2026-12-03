import { describe, expect, it } from 'vitest'
import { concurrentJudgeTargets } from '../judge'
import type { ModelProfile } from '../types'

function profile(id: string): ModelProfile {
  return {
    id,
    name: id,
    providerType: 'openai',
    baseUrl: 'https://api.openai.com/v1',
    modelId: 'm',
    timeoutMs: 60_000,
    maxOutputTokens: 8192,
    hasApiKey: true,
  }
}

describe('concurrentJudgeTargets', () => {
  it('returns every profile id for a concurrent score-all run', () => {
    const profiles = [profile('a'), profile('b'), profile('c')]
    expect(concurrentJudgeTargets(profiles, [])).toEqual(['a', 'b', 'c'])
  })

  it('skips judges that are already scoring in flight', () => {
    const profiles = [profile('a'), profile('b'), profile('c')]
    expect(concurrentJudgeTargets(profiles, ['b'])).toEqual(['a', 'c'])
  })
})

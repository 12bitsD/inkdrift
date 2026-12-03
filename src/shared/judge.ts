import type { ModelProfile } from './types'

export function concurrentJudgeTargets(
  profiles: ModelProfile[],
  inFlight: readonly string[],
): string[] {
  const busy = new Set(inFlight)
  return profiles
    .filter(profile => !busy.has(profile.id))
    .map(profile => profile.id)
}

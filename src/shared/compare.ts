import type { ModelProfile } from './types'

export type CompareProfileIds = {
  left: string
  right: string
}

export function compareProfileOptions(
  profiles: ModelProfile[],
): { id: string; label: string }[] {
  return profiles.map(profile => ({
    id: profile.id,
    label: `${profile.name} · ${profile.modelId}`,
  }))
}

export function defaultCompareProfiles(
  profiles: ModelProfile[],
  activeProfileId: string | null,
): CompareProfileIds {
  const fallback = profiles[0]?.id ?? ''
  const right = profiles.some(profile => profile.id === activeProfileId)
    ? activeProfileId!
    : fallback
  const left = profiles.find(profile => profile.id !== right)?.id ?? right
  return { left, right }
}

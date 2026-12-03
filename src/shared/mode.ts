import { DEFAULT_EPISODE_PROMPT, DEFAULT_PROMPT } from './types'

export type GenerationMode = 'oneshot' | 'episode'

export type ModeCopy = {
  briefHeading: string
  briefDescription: string
  emptyTitle: string
  emptyDescription: string
  resetLabel: string
  starterPrompt: string
  runLabel: string
  runningLabel: string
  shortcutLabel: string
}

const ONE_SHOT_COPY: ModeCopy = {
  briefHeading: 'The brief',
  briefDescription: 'One-shot generation: one model call, one SVG frame.',
  emptyTitle: 'Your next SVG lands here',
  emptyDescription: 'Write a brief and generate a single frame to see it here.',
  resetLabel: 'Reset to the Charmander prompt',
  starterPrompt: DEFAULT_PROMPT,
  runLabel: 'Generate',
  runningLabel: 'Cancel',
  shortcutLabel: 'Generate with Control or Command plus Enter',
}

const EPISODE_COPY: ModeCopy = {
  briefHeading: 'The episode brief',
  briefDescription:
    'Long-horizon refinement: each round critiques and rebuilds the previous SVG.',
  emptyTitle: 'Your episode rounds land here',
  emptyDescription:
    'Run an episode, then select any round below to inspect its SVG.',
  resetLabel: 'Reset to the animated episode starter brief',
  starterPrompt: DEFAULT_EPISODE_PROMPT,
  runLabel: 'Run episode',
  runningLabel: 'Cancel episode',
  shortcutLabel: 'Run episode with Control or Command plus Enter',
}

export function modeCopy(mode: GenerationMode): ModeCopy {
  return mode === 'episode' ? EPISODE_COPY : ONE_SHOT_COPY
}

export type EpisodeReadiness =
  | { state: 'ready' }
  | { state: 'blocked'; reason: 'no-profile' | 'empty-brief' | 'busy' }

export function episodeReadiness(input: {
  profile?: { id: string }
  brief: string
  runningCount: number
}): EpisodeReadiness {
  if (!input.profile) {
    return { state: 'blocked', reason: 'no-profile' }
  }
  if (!input.brief.trim()) {
    return { state: 'blocked', reason: 'empty-brief' }
  }
  if (input.runningCount > 0) {
    return { state: 'blocked', reason: 'busy' }
  }
  return { state: 'ready' }
}

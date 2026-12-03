import { useCallback, useRef, useState } from 'react'
import type { ModelProfile, RunRecord } from '../../shared/types'
import { errorMessage } from '../../shared/errors'
import type { ActiveGeneration } from '../types'

type GenerationContext = {
  prompt: string
  activeProfile: ModelProfile | undefined
  isDeleting: () => boolean
  episodeBusy: boolean
  invalidateSelection: () => void
  setCurrent: (record: RunRecord | null) => void
  setPrompt: (prompt: string) => void
  setError: (error: string) => void
  setNotice: (notice: string) => void
  setPendingDelete: (runId: string | null) => void
  setHistoryFilter: (filter: string) => void
  setHistoryLimit: (limit: number) => void
  prependRun: (record: RunRecord) => void
}

function activeGenerationOf(
  activeGenerations: Record<string, ActiveGeneration>,
  activeProfileId: string | null,
): ActiveGeneration | undefined {
  return activeProfileId ? activeGenerations[activeProfileId] : undefined
}

function viewedGeneration(
  pending: ActiveGeneration | undefined,
  current: RunRecord | null,
  activeGenerations: Record<string, ActiveGeneration>,
  activeGeneration?: ActiveGeneration,
): ActiveGeneration | undefined {
  if (pending) {
    return pending
  }
  if (current && activeGenerations[current.profileId]) {
    return activeGenerations[current.profileId]
  }
  return activeGeneration
}

function canStartGeneration(
  profile: ModelProfile | undefined,
  activeGenerations: Record<string, ActiveGeneration>,
  guard: Set<string>,
  prompt: string,
): boolean {
  if (!profile || !prompt.trim()) {
    return false
  }
  return !activeGenerations[profile.id] && !guard.has(profile.id)
}

// In-flight single generations: the active-generation registry, the pending
// ("generating…") view switch, and the guard that blocks double-submits.
export function useGeneration({
  prompt,
  activeProfile,
  isDeleting,
  episodeBusy,
  invalidateSelection,
  setCurrent,
  setPrompt,
  setError,
  setNotice,
  setPendingDelete,
  setHistoryFilter,
  setHistoryLimit,
  prependRun,
}: GenerationContext) {
  const [activeGenerations, setActiveGenerations] = useState<
    Record<string, ActiveGeneration>
  >({})
  const [pendingGenerationId, setPendingGenerationId] = useState<string | null>(
    null,
  )
  const pendingGenerationRef = useRef<string | null>(null)
  const generationGuard = useRef(new Set<string>())

  const showGeneration = useCallback((generationId: string | null) => {
    pendingGenerationRef.current = generationId
    setPendingGenerationId(generationId)
  }, [])

  const generate = useCallback(async () => {
    if (
      episodeBusy ||
      isDeleting() ||
      !canStartGeneration(
        activeProfile,
        activeGenerations,
        generationGuard.current,
        prompt,
      )
    ) {
      return
    }
    invalidateSelection()
    const profile = activeProfile!
    const cleanPrompt = prompt.trim()
    generationGuard.current.add(profile.id)
    const generation: ActiveGeneration = {
      id: crypto.randomUUID(),
      profileId: profile.id,
      profileName: profile.name,
      modelId: profile.modelId,
      prompt: cleanPrompt,
      startedAt: Date.now(),
      timeoutMs: profile.timeoutMs,
    }
    setActiveGenerations(previous => ({
      ...previous,
      [generation.profileId]: generation,
    }))
    showGeneration(generation.id)
    setCurrent(null)
    setPrompt(cleanPrompt)
    setError('')
    setNotice('')
    setPendingDelete(null)
    setHistoryFilter('all')
    setHistoryLimit(50)
    try {
      const record = await window.inkdrift.generate(
        generation.profileId,
        generation.prompt,
      )
      prependRun(record)
      if (pendingGenerationRef.current === generation.id) {
        setCurrent(record)
        showGeneration(null)
      }
      if (record.status === 'succeeded') {
        setNotice(
          `${generation.profileName}: new frame added to history. Your baseline is unchanged.`,
        )
      }
    } catch (cause) {
      if (pendingGenerationRef.current === generation.id) {
        showGeneration(null)
      }
      setError(
        `${generation.profileName}: ${errorMessage(cause, 'Generation failed')}`,
      )
    } finally {
      generationGuard.current.delete(generation.profileId)
      setActiveGenerations(previous =>
        Object.fromEntries(
          Object.entries(previous).filter(
            ([profileId]) => profileId !== generation.profileId,
          ),
        ),
      )
    }
  }, [
    activeGenerations,
    activeProfile,
    episodeBusy,
    isDeleting,
    invalidateSelection,
    prependRun,
    prompt,
    setCurrent,
    setError,
    setHistoryFilter,
    setHistoryLimit,
    setNotice,
    setPendingDelete,
    setPrompt,
    showGeneration,
  ])

  return {
    activeGenerations,
    pendingGenerationId,
    showGeneration,
    generate,
  }
}

export { activeGenerationOf, viewedGeneration }

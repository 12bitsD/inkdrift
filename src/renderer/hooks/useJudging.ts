import { useCallback, useEffect, useRef, useState } from 'react'
import type { JudgeScore, ModelProfile, RunRecord } from '../../shared/types'
import { errorMessage } from '../../shared/errors'
import { concurrentJudgeTargets } from '../../shared/judge'

type InFlightJudge = {
  runId: string
  judgeId: string
}

// Concurrent judge scoring: each (run, judge) pair tracks its own in-flight
// state, so scoring one judge never blocks scoring with others.
export function useJudging(
  current: RunRecord | null,
  profiles: ModelProfile[],
  setError: (error: string) => void,
) {
  const runId = current?.id ?? null
  const [judgeProfileId, setJudgeProfileId] = useState<string | null>(null)
  const [prevRunId, setPrevRunId] = useState(runId)
  const [scores, setScores] = useState<JudgeScore[]>([])
  const [inFlight, setInFlight] = useState<InFlightJudge[]>([])
  const activeRunId = useRef(runId)

  if (prevRunId !== runId) {
    setPrevRunId(runId)
    setScores([])
  }

  useEffect(() => {
    activeRunId.current = runId
    let mounted = true
    if (runId) {
      void window.inkdrift
        .getScores(runId)
        .then(loaded => {
          if (mounted) {
            setScores(loaded)
          }
        })
        .catch(() => {})
    }
    return () => {
      mounted = false
    }
  }, [runId])

  const judgingIds = inFlight
    .filter(item => item.runId === runId)
    .map(item => item.judgeId)

  const scoreWith = useCallback(
    async (targetJudgeId: string) => {
      if (!runId) {
        return
      }
      const entry = { runId, judgeId: targetJudgeId }
      setInFlight(previous => {
        const duplicate = previous.some(
          item => item.runId === runId && item.judgeId === targetJudgeId,
        )
        return duplicate ? previous : [...previous, entry]
      })
      setError('')
      try {
        await window.inkdrift.scoreRun(runId, targetJudgeId)
        const loaded = await window.inkdrift.getScores(runId)
        if (activeRunId.current === runId) {
          setScores(loaded)
        }
      } catch (cause) {
        setError(errorMessage(cause, 'Scoring failed'))
      } finally {
        setInFlight(previous =>
          previous.filter(
            item => !(item.runId === runId && item.judgeId === targetJudgeId),
          ),
        )
      }
    },
    [runId, setError],
  )

  const scoreCurrent = useCallback(async () => {
    if (judgeProfileId) {
      await scoreWith(judgeProfileId)
    }
  }, [judgeProfileId, scoreWith])

  const scoreAll = useCallback(async () => {
    const targets = concurrentJudgeTargets(profiles, judgingIds)
    await Promise.allSettled(targets.map(id => scoreWith(id)))
  }, [profiles, judgingIds, scoreWith])

  const chooseJudgeProfile = useCallback((profileId: string | null) => {
    setJudgeProfileId(profileId)
    void window.inkdrift.setJudgeProfile(profileId).catch(() => {})
  }, [])

  return {
    judgeProfileId,
    setJudgeProfileId,
    scores,
    judgingIds,
    scoreCurrent,
    scoreAll,
    chooseJudgeProfile,
  }
}

import { useCallback, useEffect, useState } from 'react'
import type { JudgeScore, RunRecord } from '../../shared/types'

// Judge profile selection and the score list for the run being viewed.
export function useJudging(
  current: RunRecord | null,
  setError: (error: string) => void,
) {
  const [judgeProfileId, setJudgeProfileId] = useState<string | null>(null)
  const [scores, setScores] = useState<JudgeScore[]>([])
  const [judging, setJudging] = useState(false)

  useEffect(() => {
    let mounted = true
    const value = current
      ? window.inkdrift.getScores(current.id).catch(() => [] as JudgeScore[])
      : Promise.resolve([] as JudgeScore[])
    void value.then(loaded => {
      if (mounted) {
        setScores(loaded)
      }
    })
    return () => {
      mounted = false
    }
  }, [current])

  const scoreCurrent = useCallback(async () => {
    if (!current || !judgeProfileId || judging) {
      return
    }
    setJudging(true)
    setError('')
    try {
      await window.inkdrift.scoreRun(current.id, judgeProfileId)
      setScores(await window.inkdrift.getScores(current.id))
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Scoring failed')
    } finally {
      setJudging(false)
    }
  }, [current, judgeProfileId, judging, setError])

  const chooseJudgeProfile = useCallback((profileId: string | null) => {
    setJudgeProfileId(profileId)
    void window.inkdrift.setJudgeProfile(profileId).catch(() => {})
  }, [])

  return {
    judgeProfileId,
    setJudgeProfileId,
    scores,
    judging,
    scoreCurrent,
    chooseJudgeProfile,
  }
}

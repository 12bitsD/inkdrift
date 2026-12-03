import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import {
  defaultCompareProfiles,
  type CompareProfileIds,
} from '../../shared/compare'
import type { JudgeScore, ModelProfile, RunRecord } from '../../shared/types'
import type { PlaybackCommand } from '../components/SvgPlayer'

export type CompareSide = 'left' | 'right'
type CompareRecords = Record<CompareSide, RunRecord | null>
type CompareScores = Record<CompareSide, JudgeScore[]>

type CompareLabInput = {
  profiles: ModelProfile[]
  activeProfileId: string | null
  prompt: string
  baselineRevision: number
}

async function loadBaselineSide(
  profileId: string,
  prompt: string,
): Promise<{ record: RunRecord | null; scores: JudgeScore[] }> {
  if (!profileId || !prompt.trim()) {
    return { record: null, scores: [] }
  }
  const record = await window.inkdrift
    .getBaseline(profileId, prompt.trim())
    .catch(() => null)
  if (!record) {
    return { record: null, scores: [] }
  }
  const scores = await window.inkdrift
    .getScores(record.id)
    .catch(() => [] as JudgeScore[])
  return { record, scores }
}

// Compare Lab pairs each model's saved baseline for the current brief.
export function useCompareLab({
  profiles,
  activeProfileId,
  prompt,
  baselineRevision,
}: CompareLabInput) {
  const [selection, setSelection] = useState<CompareProfileIds>({
    left: '',
    right: '',
  })
  const compareProfileIds = useMemo<CompareProfileIds>(() => {
    const defaults = defaultCompareProfiles(profiles, activeProfileId)
    const valid = (id: string) => profiles.some(p => p.id === id)
    return {
      left: valid(selection.left) ? selection.left : defaults.left,
      right: valid(selection.right) ? selection.right : defaults.right,
    }
  }, [profiles, activeProfileId, selection])
  const [compareRecords, setCompareRecords] = useState<CompareRecords>({
    left: null,
    right: null,
  })
  const [compareScores, setCompareScores] = useState<CompareScores>({
    left: [],
    right: [],
  })
  const [syncPlayback, setSyncPlayback] = useState(true)
  const [leftCommand, setLeftCommand] = useState<PlaybackCommand | null>(null)
  const [rightCommand, setRightCommand] = useState<PlaybackCommand | null>(null)

  useEffect(() => {
    let mounted = true
    void Promise.all([
      loadBaselineSide(compareProfileIds.left, prompt),
      loadBaselineSide(compareProfileIds.right, prompt),
    ]).then(([left, right]) => {
      if (mounted) {
        setCompareRecords({ left: left.record, right: right.record })
        setCompareScores({ left: left.scores, right: right.scores })
      }
    })
    return () => {
      mounted = false
    }
  }, [compareProfileIds, prompt, baselineRevision])

  const selectCompareProfile = useCallback(
    (side: CompareSide, profileId: string) => {
      setSelection(previous => ({ ...previous, [side]: profileId }))
    },
    [],
  )

  const commandSeq = useRef(0)
  const issuePlayback = useCallback(
    (side: 'both' | CompareSide, type: PlaybackCommand['type']) => {
      commandSeq.current += 1
      const command: PlaybackCommand = { type, seq: commandSeq.current }
      if (side === 'both' || side === 'left') {
        setLeftCommand(command)
      }
      if (side === 'both' || side === 'right') {
        setRightCommand(command)
      }
    },
    [],
  )

  return {
    compareProfileIds,
    compareRecords,
    compareScores,
    syncPlayback,
    setSyncPlayback,
    leftCommand,
    rightCommand,
    selectCompareProfile,
    issuePlayback,
  }
}

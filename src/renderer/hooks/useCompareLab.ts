import { useCallback, useEffect, useRef, useState } from 'react'
import type { JudgeScore, RunRecord } from '../../shared/types'
import type { PlaybackCommand } from '../components/SvgPlayer'

export type CompareSide = 'left' | 'right'
type CompareIds = Record<CompareSide, string>
type CompareRecords = Record<CompareSide, RunRecord | null>
type CompareScores = Record<CompareSide, JudgeScore[]>

// The compare lab: selected run pair, their records and scores, playback
// sync, and the per-side playback command channel.
export function useCompareLab() {
  const [compareIds, setCompareIds] = useState<CompareIds>({
    left: '',
    right: '',
  })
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
  const [rightCommand, setRightCommand] = useState<PlaybackCommand | null>(
    null,
  )

  useEffect(() => {
    let mounted = true
    const loadSide = async (runId: string) => {
      if (!runId) {
        return { record: null, scores: [] as JudgeScore[] }
      }
      const [record, scores] = await Promise.all([
        window.inkdrift.getRun(runId).catch(() => null),
        window.inkdrift.getScores(runId).catch(() => [] as JudgeScore[]),
      ])
      return { record, scores }
    }
    void Promise.all([
      loadSide(compareIds.left),
      loadSide(compareIds.right),
    ]).then(([left, right]) => {
      if (mounted) {
        setCompareRecords({ left: left.record, right: right.record })
        setCompareScores({ left: left.scores, right: right.scores })
      }
    })
    return () => {
      mounted = false
    }
  }, [compareIds])

  const selectCompareRun = useCallback(
    (side: CompareSide, runId: string) => {
      setCompareIds(previous => ({ ...previous, [side]: runId }))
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
    compareIds,
    compareRecords,
    compareScores,
    syncPlayback,
    setSyncPlayback,
    leftCommand,
    rightCommand,
    selectCompareRun,
    issuePlayback,
  }
}

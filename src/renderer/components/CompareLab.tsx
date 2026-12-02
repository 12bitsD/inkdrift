import { latestSucceededScore } from '../../shared/episode'
import type {
  Episode,
  JudgeScore,
  RunMetadata,
  RunRecord,
} from '../../shared/types'
import { SvgPlayer } from './SvgPlayer'
import type { PlaybackCommand } from './SvgPlayer'

type Side = 'left' | 'right'

type CompareLabProps = {
  runs: RunMetadata[]
  episodes: Episode[]
  leftId: string
  rightId: string
  left: RunRecord | null
  right: RunRecord | null
  leftScores: JudgeScore[]
  rightScores: JudgeScore[]
  sync: boolean
  leftCommand: PlaybackCommand | null
  rightCommand: PlaybackCommand | null
  onSelect: (side: Side, runId: string) => void
  onSyncChange: (value: boolean) => void
  onCommand: (side: 'both' | Side, type: PlaybackCommand['type']) => void
}

function runLabel(run: RunMetadata, episodes: Episode[]): string {
  const episode = run.episodeId
    ? episodes.find(candidate => candidate.id === run.episodeId)
    : undefined
  const round = episode && run.roundIndex
    ? `${episode.profileName} r${String(run.roundIndex)}/${String(episode.maxRounds)}`
    : `${run.profileName} single`
  return `${round} · ${run.modelId} · ${run.status} · ${run.createdAt.slice(0, 16).replace('T', ' ')}`
}

function SideMeta({ run, scores, label }: {
  run: RunRecord | null
  scores: JudgeScore[]
  label: string
}) {
  if (!run) {
    return <p className="compare-meta">Select a {label} frame.</p>
  }
  const score = latestSucceededScore(scores)
  return (
    <div className="compare-meta">
      <span>{run.profileName} · {run.modelId}</span>
      <span>
        {run.episodeId
          ? `Round ${String(run.roundIndex ?? '?')} of episode`
          : 'Single generation'}
        {' · '}{run.status}
      </span>
      {score && (
        <span className="compare-score">
          Score {score.overall?.toFixed(1)} by {score.judgeProfileName}
          {score.selfJudge ? ' (self-judged)' : ''}
        </span>
      )}
    </div>
  )
}

export function CompareLab({
  runs,
  episodes,
  leftId,
  rightId,
  left,
  right,
  leftScores,
  rightScores,
  sync,
  leftCommand,
  rightCommand,
  onSelect,
  onSyncChange,
  onCommand,
}: CompareLabProps) {
  const options = runs.filter(run => run.hasSvg)
  return (
    <section className="compare-lab" aria-label="Comparison lab">
      <div className="compare-controls">
        <span className="eyebrow">COMPARE LAB</span>
        <select
          aria-label="Left frame"
          value={leftId}
          onChange={event => onSelect('left', event.target.value)}
        >
          <option value="">Left frame…</option>
          {options.map(run => (
            <option key={run.id} value={run.id}>
              {runLabel(run, episodes)}
            </option>
          ))}
        </select>
        <select
          aria-label="Right frame"
          value={rightId}
          onChange={event => onSelect('right', event.target.value)}
        >
          <option value="">Right frame…</option>
          {options.map(run => (
            <option key={run.id} value={run.id}>
              {runLabel(run, episodes)}
            </option>
          ))}
        </select>
        <div className="playback-controls" role="group" aria-label="Playback">
          {(['play', 'pause', 'replay'] as const).map(action => (
            <button
              key={action}
              className="button secondary"
              type="button"
              onClick={() => onCommand('both', action)}
            >
              {action.charAt(0).toUpperCase() + action.slice(1)}
            </button>
          ))}
          <label className="sync-toggle">
            <input
              type="checkbox"
              checked={sync}
              onChange={event => onSyncChange(event.target.checked)}
            />
            Sync playback
          </label>
        </div>
      </div>
      <div className="compare-grid">
        {(['left', 'right'] as const).map(side => {
          const record = side === 'left' ? left : right
          const scores = side === 'left' ? leftScores : rightScores
          const sideCommand = side === 'left' ? leftCommand : rightCommand
          return (
            <div className="compare-side" key={side}>
              {record?.svg
                ? (
                  <SvgPlayer
                    svg={record.svg}
                    command={sideCommand}
                    startPaused
                    title={`${side} frame`}
                  />
                )
                : <div className="compare-empty">No {side} frame</div>}
              {!sync && record?.svg && (
                <div
                  className="playback-controls"
                  role="group"
                  aria-label={`${side} playback`}
                >
                  {(['play', 'pause', 'replay'] as const).map(action => (
                    <button
                      key={action}
                      className="button secondary"
                      type="button"
                      onClick={() => onCommand(side, action)}
                    >
                      {action.charAt(0).toUpperCase() + action.slice(1)}
                    </button>
                  ))}
                </div>
              )}
              <SideMeta run={record} scores={scores} label={side} />
            </div>
          )
        })}
      </div>
    </section>
  )
}

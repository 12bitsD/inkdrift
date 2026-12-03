import { compareProfileOptions } from '../../shared/compare'
import { latestSucceededScore } from '../../shared/episode'
import type {
  JudgeScore,
  ModelProfile,
  RunRecord,
} from '../../shared/types'
import { SvgPlayer } from './SvgPlayer'
import type { PlaybackCommand } from './SvgPlayer'

type Side = 'left' | 'right'

type CompareLabProps = {
  profiles: ModelProfile[]
  compareProfileIds: { left: string; right: string }
  left: RunRecord | null
  right: RunRecord | null
  leftScores: JudgeScore[]
  rightScores: JudgeScore[]
  sync: boolean
  leftCommand: PlaybackCommand | null
  rightCommand: PlaybackCommand | null
  onSelect: (side: Side, profileId: string) => void
  onSyncChange: (value: boolean) => void
  onCommand: (side: 'both' | Side, type: PlaybackCommand['type']) => void
}

function SideMeta({ run, scores, profileSelected }: {
  run: RunRecord | null
  scores: JudgeScore[]
  profileSelected: boolean
}) {
  if (!run) {
    return (
      <p className="compare-meta">
        {profileSelected
          ? 'No baseline saved for this model and brief. Generate a frame and choose Set as baseline.'
          : 'Select a model to view its baseline.'}
      </p>
    )
  }
  const score = latestSucceededScore(scores)
  return (
    <div className="compare-meta">
      <span>{run.profileName} · {run.modelId} · Baseline</span>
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
  profiles,
  compareProfileIds,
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
  const options = compareProfileOptions(profiles)
  return (
    <section className="compare-lab" aria-label="Comparison lab">
      <div className="compare-controls">
        <span className="eyebrow">COMPARE BASELINES</span>
        {(['left', 'right'] as const).map(side => (
          <select
            key={side}
            aria-label={`${side} model baseline`}
            value={compareProfileIds[side]}
            onChange={event => onSelect(side, event.target.value)}
          >
            <option value="">Select {side} model…</option>
            {options.map(option => (
              <option key={option.id} value={option.id}>{option.label}</option>
            ))}
          </select>
        ))}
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
                    title={`${side} baseline`}
                  />
                )
                : <div className="compare-empty">No {side} baseline</div>}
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
              <SideMeta
                run={record}
                scores={scores}
                profileSelected={Boolean(compareProfileIds[side])}
              />
            </div>
          )
        })}
      </div>
    </section>
  )
}

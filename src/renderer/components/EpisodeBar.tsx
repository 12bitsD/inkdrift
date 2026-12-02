import {
  MAX_EPISODE_ROUNDS,
  MIN_EPISODE_ROUNDS,
  clampEpisodeRounds,
  episodeStatusLabel,
} from '../../shared/episode'
import type { EpisodeProgressEvent } from '../../shared/types'
import { Icon } from './Icon'

type EpisodeBarProps = {
  rounds: number
  animate: boolean
  busy: boolean
  canRun: boolean
  activeModelId: string
  progress: EpisodeProgressEvent | null
  onRoundsChange: (value: number) => void
  onAnimateChange: (value: boolean) => void
  onLoadStarter: () => void
  onRun: () => void
  onCancel: () => void
}

export function EpisodeBar({
  rounds,
  animate,
  busy,
  canRun,
  activeModelId,
  progress,
  onRoundsChange,
  onAnimateChange,
  onLoadStarter,
  onRun,
  onCancel,
}: EpisodeBarProps) {
  return (
    <section className="episode-bar" aria-label="Episode controls">
      <div className="episode-controls">
        <label>
          Rounds
          <input
            type="number"
            min={MIN_EPISODE_ROUNDS}
            max={MAX_EPISODE_ROUNDS}
            value={rounds}
            disabled={busy}
            onChange={event => onRoundsChange(
              clampEpisodeRounds(event.target.valueAsNumber),
            )}
          />
        </label>
        <label className="episode-animate">
          <input
            type="checkbox"
            checked={animate}
            disabled={busy}
            onChange={event => onAnimateChange(event.target.checked)}
          />
          Animated (SMIL)
        </label>
        <button
          className="button secondary"
          type="button"
          disabled={busy}
          onClick={onLoadStarter}
        >
          Starter brief
        </button>
        {busy ? (
          <button className="button secondary" type="button" onClick={onCancel}>
            <Icon name="close" size={15} /> Cancel episode
          </button>
        ) : (
          <button
            className="button primary"
            type="button"
            disabled={!canRun}
            onClick={onRun}
          >
            Run episode
          </button>
        )}
      </div>
      {busy && progress && (
        <p className="episode-progress" role="status">
          {episodeStatusLabel(progress.status)} · round {progress.roundIndex}/
          {progress.maxRounds} · {activeModelId}
        </p>
      )}
      {busy && progress === null && (
        <p className="episode-progress" role="status">Starting episode…</p>
      )}
      {!busy && (
        <p className="episode-hint">
          Each round is a real model call that critiques and rebuilds the
          previous frame. Starter brief loads a polished animated scene prompt.
        </p>
      )}
    </section>
  )
}

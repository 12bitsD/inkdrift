import { episodeStatusLabel } from '../../shared/episode'
import type { Episode } from '../../shared/types'
import { formatDate } from '../utils'

type EpisodeListProps = {
  episodes: Episode[]
  activeEpisodeId: string | null
  onSelectRound: (runId: string) => void
}

export function EpisodeList({
  episodes,
  activeEpisodeId,
  onSelectRound,
}: EpisodeListProps) {
  if (episodes.length === 0) {
    return null
  }
  return (
    <section className="episode-list" aria-label="Episodes">
      <span className="eyebrow">EPISODES</span>
      <ul>
        {episodes.map(episode => (
          <li
            key={episode.id}
            className={episode.id === activeEpisodeId ? 'active' : ''}
          >
            <div className="episode-summary">
              <strong>{episode.profileName}</strong> · {episode.modelId}
              <span className={`episode-status ${episode.status}`}>
                {episodeStatusLabel(episode.status)}
              </span>
              <span>
                {episode.roundRunIds.length}/{episode.maxRounds} rounds
                {episode.animate ? ' · animated' : ''}
              </span>
              <time>{formatDate(episode.createdAt)}</time>
              {episode.errorMessage && <p>{episode.errorMessage}</p>}
            </div>
            {episode.roundRunIds.length > 0 && (
              <ol className="episode-rounds">
                {episode.roundRunIds.map((runId, index) => (
                  <li key={runId}>
                    <button type="button" onClick={() => onSelectRound(runId)}>
                      Round {index + 1}
                    </button>
                  </li>
                ))}
              </ol>
            )}
          </li>
        ))}
      </ul>
    </section>
  )
}

import type { JudgeScore, ModelProfile, RunRecord } from '../../shared/types'
import { formatDate } from '../utils'

type JudgePanelProps = {
  current: RunRecord | null
  profiles: ModelProfile[]
  judgeProfileId: string | null
  scores: JudgeScore[]
  busy: boolean
  onJudgeProfileChange: (profileId: string | null) => void
  onScore: () => void
}

function ScoreCard({ score }: { score: JudgeScore }) {
  if (score.status === 'failed') {
    return (
      <li className="score-card failed">
        <strong>{score.judgeProfileName}</strong> · {score.judgeModelId}
        {score.selfJudge && <span className="badge">SELF-JUDGED</span>}
        <p>Scoring failed: {score.errorMessage ?? 'unknown error'}</p>
        <time>{formatDate(score.createdAt)}</time>
      </li>
    )
  }
  return (
    <li className="score-card">
      <strong>{score.judgeProfileName}</strong> · {score.judgeModelId}
      {score.selfJudge && <span className="badge">SELF-JUDGED</span>}
      <span className="score-overall">{score.overall?.toFixed(1)}</span>
      <dl className="score-dims">
        <div><dt>Composition</dt><dd>{score.dimensions?.composition}</dd></div>
        <div>
          <dt>Expressiveness</dt>
          <dd>{score.dimensions?.expressiveness}</dd>
        </div>
        <div>
          <dt>Technical</dt>
          <dd>{score.dimensions?.technicalQuality}</dd>
        </div>
        <div>
          <dt>Adherence</dt>
          <dd>{score.dimensions?.promptAdherence}</dd>
        </div>
      </dl>
      {score.critique && <p className="score-critique">{score.critique}</p>}
      <time>{formatDate(score.createdAt)}</time>
    </li>
  )
}

export function JudgePanel({
  current,
  profiles,
  judgeProfileId,
  scores,
  busy,
  onJudgeProfileChange,
  onScore,
}: JudgePanelProps) {
  const scorable = current?.status === 'succeeded' && current.svg !== null
  return (
    <section className="judge-panel" aria-label="LLM judge">
      <div className="judge-controls">
        <span className="eyebrow">JUDGE</span>
        <select
          aria-label="Judge profile"
          value={judgeProfileId ?? ''}
          onChange={event => onJudgeProfileChange(event.target.value || null)}
        >
          <option value="">No judge selected</option>
          {profiles.map(profile => (
            <option key={profile.id} value={profile.id}>
              {profile.name} · {profile.modelId}
            </option>
          ))}
        </select>
        <button
          className="button secondary"
          type="button"
          disabled={!scorable || !judgeProfileId || busy}
          onClick={onScore}
        >
          {busy ? 'Scoring…' : 'Score this frame'}
        </button>
        {current && judgeProfileId === current.profileId && (
          <span className="badge">SELF-JUDGE</span>
        )}
      </div>
      {scores.length > 0 && (
        <ul className="score-list">
          {scores.map(score => <ScoreCard key={score.id} score={score} />)}
        </ul>
      )}
    </section>
  )
}

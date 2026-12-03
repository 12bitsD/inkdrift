import type { JudgeScore, ModelProfile, RunRecord } from '../../shared/types'
import { formatDate } from '../utils'

type JudgePanelProps = {
  current: RunRecord | null
  profiles: ModelProfile[]
  judgeProfileId: string | null
  scores: JudgeScore[]
  judgingIds: string[]
  onJudgeProfileChange: (profileId: string | null) => void
  onScore: () => void
  onScoreAll: () => void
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
      {score.critique && <p className="score-critique">{score.critique}</p>}
      <time>{formatDate(score.createdAt)}</time>
    </li>
  )
}

function PendingCard({ profile }: { profile: ModelProfile }) {
  return (
    <li className="score-card pending" aria-label={`${profile.name} scoring`}>
      <strong>{profile.name}</strong> · {profile.modelId}
      <span className="score-pending">
        <span className="generation-spinner small" /> Scoring…
      </span>
    </li>
  )
}

function controlState(
  current: RunRecord | null,
  profiles: ModelProfile[],
  judgeProfileId: string | null,
  judgingIds: string[],
) {
  const scorable = current?.status === 'succeeded' && current.svg !== null
  const selectedBusy = judgeProfileId
    ? judgingIds.includes(judgeProfileId)
    : false
  const allBusy = profiles.length > 0 && judgingIds.length >= profiles.length
  return { scorable, selectedBusy, allBusy }
}

function JudgeControls({
  current,
  profiles,
  judgeProfileId,
  judgingIds,
  onJudgeProfileChange,
  onScore,
  onScoreAll,
}: Omit<JudgePanelProps, 'scores'>) {
  const state = controlState(current, profiles, judgeProfileId, judgingIds)
  const { scorable, selectedBusy, allBusy } = state
  return (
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
        disabled={!scorable || !judgeProfileId || selectedBusy}
        onClick={onScore}
      >
        {selectedBusy ? 'Scoring…' : 'Score this frame'}
      </button>
      <button
        className="button secondary"
        type="button"
        disabled={!scorable || profiles.length === 0 || allBusy}
        onClick={onScoreAll}
      >
        Score all ({profiles.length})
      </button>
      {current && judgeProfileId === current.profileId && (
        <span className="badge">SELF-JUDGE</span>
      )}
    </div>
  )
}

function pendingProfilesFor(
  profiles: ModelProfile[],
  scores: JudgeScore[],
  judgingIds: string[],
): ModelProfile[] {
  const hasV2Score = (profileId: string) =>
    scores.some(
      score =>
        score.judgeProfileId === profileId
        && score.judgePromptVersion === 'judge-v2-strict',
    )
  return profiles.filter(
    profile => judgingIds.includes(profile.id) && !hasV2Score(profile.id),
  )
}

export function JudgePanel({
  current,
  profiles,
  judgeProfileId,
  scores,
  judgingIds,
  onJudgeProfileChange,
  onScore,
  onScoreAll,
}: JudgePanelProps) {
  const pending = pendingProfilesFor(profiles, scores, judgingIds)
  return (
    <section className="judge-panel" aria-label="LLM judge">
      <JudgeControls
        current={current}
        profiles={profiles}
        judgeProfileId={judgeProfileId}
        judgingIds={judgingIds}
        onJudgeProfileChange={onJudgeProfileChange}
        onScore={onScore}
        onScoreAll={onScoreAll}
      />
      {(scores.length > 0 || pending.length > 0) && (
        <ul className="score-list">
          {pending.map(profile => (
            <PendingCard key={profile.id} profile={profile} />
          ))}
          {[...scores].reverse().map(score => (
            <ScoreCard key={score.id} score={score} />
          ))}
        </ul>
      )}
    </section>
  )
}

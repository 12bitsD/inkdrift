import {
  episodeReadiness,
  modeCopy,
  type GenerationMode,
} from '../../shared/mode'
import type {
  Episode,
  EpisodeProgressEvent,
  JudgeScore,
  ModelProfile,
  RunMetadata,
  RunRecord,
} from '../../shared/types'
import type { ActiveGeneration } from '../types'
import { CompareLab } from './CompareLab'
import { EpisodeBar } from './EpisodeBar'
import { EpisodeList } from './EpisodeList'
import { Icon } from './Icon'
import { JudgePanel } from './JudgePanel'
import { RunPanel } from './RunPanel'
import type { PlaybackCommand } from './SvgPlayer'

type WorkspaceProps = {
  mode: GenerationMode
  prompt: string
  deleting: boolean
  error: string
  notice: string
  zoom: number
  baseline: RunRecord | null
  current: RunRecord | null
  activeProfile?: ModelProfile
  pendingGeneration?: ActiveGeneration
  pendingDelete: string | null
  inert: boolean
  profiles: ModelProfile[]
  episodes: Episode[]
  episodeBusy: boolean
  rounds: number
  episodeAnimate: boolean
  episodeProgress: EpisodeProgressEvent | null
  judgeProfileId: string | null
  scores: JudgeScore[]
  judgingIds: string[]
  compareProfileIds: { left: string; right: string }
  compareRecords: { left: RunRecord | null; right: RunRecord | null }
  compareScores: { left: JudgeScore[]; right: JudgeScore[] }
  syncPlayback: boolean
  leftCommand: PlaybackCommand | null
  rightCommand: PlaybackCommand | null
  onModeChange: (mode: GenerationMode) => void
  onPromptChange: (value: string) => void
  onPersistPrompt: () => void
  onDismissMessage: () => void
  onZoomChange: (value: number) => void
  onCode: (run: RunRecord) => void
  onDelete: (run: RunMetadata) => Promise<void>
  onSetBaseline: () => void
  onRoundsChange: (value: number) => void
  onAnimateChange: (value: boolean) => void
  onRunEpisode: () => void
  onCancelEpisode: () => void
  onJudgeProfileChange: (profileId: string | null) => void
  onScore: () => void
  onScoreAll: () => void
  onCompareSelect: (side: 'left' | 'right', runId: string) => void
  onSyncChange: (value: boolean) => void
  onPlaybackCommand: (
    side: 'both' | 'left' | 'right',
    type: PlaybackCommand['type'],
  ) => void
  onSelectEpisodeRound: (runId: string) => void
}

function ModeSwitch({ mode, onModeChange }: {
  mode: GenerationMode
  onModeChange: (mode: GenerationMode) => void
}) {
  return (
    <div className="mode-switch" role="group" aria-label="Generation mode">
      {(['oneshot', 'episode'] as const).map(option => (
        <button
          key={option}
          type="button"
          className={option === mode ? 'active' : ''}
          aria-pressed={option === mode}
          onClick={() => onModeChange(option)}
        >
          {option === 'oneshot' ? 'One-shot' : 'Episode'}
        </button>
      ))}
    </div>
  )
}

function PromptStrip({
  mode,
  prompt,
  deleting,
  onModeChange,
  onPromptChange,
  onPersistPrompt,
}: {
  mode: GenerationMode
  prompt: string
  deleting: boolean
  onModeChange: (mode: GenerationMode) => void
  onPromptChange: (value: string) => void
  onPersistPrompt: () => void
}) {
  const copy = modeCopy(mode)
  return (
    <section className="prompt-strip" aria-labelledby="prompt-heading">
      <div className="prompt-number">01</div>
      <div className="prompt-content">
        <div className="prompt-heading">
          <div>
            <h2 id="prompt-heading">{copy.briefHeading}</h2>
            <p>{copy.briefDescription}</p>
          </div>
          <div className="prompt-tools">
            <ModeSwitch mode={mode} onModeChange={onModeChange} />
            <span className="prompt-shortcut" aria-label={copy.shortcutLabel}>
              <kbd>Ctrl / Cmd</kbd><kbd>Enter</kbd>
            </span>
          </div>
        </div>
        <label className="visually-hidden" htmlFor="svg-prompt">
          SVG generation prompt
        </label>
        <textarea
          id="svg-prompt"
          value={prompt}
          onChange={event => onPromptChange(event.target.value)}
          disabled={deleting}
          rows={2}
          maxLength={100000}
          spellCheck={false}
          onBlur={onPersistPrompt}
        />
      </div>
      <button
        className="icon-button prompt-reset"
        type="button"
        aria-label={copy.resetLabel}
        title={copy.resetLabel}
        onClick={() => onPromptChange(copy.starterPrompt)}
        disabled={deleting}
      >
        <Icon name="refresh" />
      </button>
    </section>
  )
}

function AppMessage({ error, notice, onDismiss }: {
  error: string
  notice: string
  onDismiss: () => void
}) {
  if (!error && !notice) {
    return null
  }
  const className = error ? 'app-message error' : 'app-message'
  return (
    <div className={className} role={error ? 'alert' : 'status'}>
      <span>{error || notice}</span>
      <button type="button" aria-label="Dismiss message" onClick={onDismiss}>
        <Icon name="close" size={15} />
      </button>
    </div>
  )
}

function ViewControls({ zoom, onZoomChange }: {
  zoom: number
  onZoomChange: (value: number) => void
}) {
  return (
    <div className="view-controls" aria-label="Comparison zoom controls">
      <span className="eyebrow">VIEW</span>
      <button
        className="icon-button"
        type="button"
        aria-label="Zoom out"
        title="Zoom out"
        disabled={zoom <= 50}
        onClick={() => onZoomChange(Math.max(50, zoom - 25))}
      >
        −
      </button>
      <output className="zoom-value" aria-label="Zoom level">{zoom}%</output>
      <button
        className="icon-button"
        type="button"
        aria-label="Zoom in"
        title="Zoom in"
        disabled={zoom >= 200}
        onClick={() => onZoomChange(Math.min(200, zoom + 25))}
      >
        +
      </button>
      <button
        className="button secondary fit-button"
        type="button"
        disabled={zoom === 100}
        onClick={() => onZoomChange(100)}
      >
        Fit
      </button>
    </div>
  )
}

function CurrentActions({ current, baseline, deleting, onSetBaseline }: {
  current: RunRecord | null
  baseline: RunRecord | null
  deleting: boolean
  onSetBaseline: () => void
}) {
  if (current?.status !== 'succeeded' || baseline?.id === current.id) {
    return null
  }
  return (
    <div className="current-actions">
      <button
        className="button secondary"
        type="button"
        title="Set as baseline (Ctrl/Cmd+B)"
        disabled={deleting}
        onClick={onSetBaseline}
      >
        <Icon name="baseline" /> Set as baseline
      </button>
    </div>
  )
}

export function Workspace({
  mode,
  prompt,
  deleting,
  error,
  notice,
  zoom,
  baseline,
  current,
  activeProfile,
  pendingGeneration,
  pendingDelete,
  inert,
  profiles,
  episodes,
  episodeBusy,
  rounds,
  episodeAnimate,
  episodeProgress,
  judgeProfileId,
  scores,
  judgingIds,
  compareProfileIds,
  compareRecords,
  compareScores,
  syncPlayback,
  leftCommand,
  rightCommand,
  onModeChange,
  onPromptChange,
  onPersistPrompt,
  onDismissMessage,
  onZoomChange,
  onCode,
  onDelete,
  onSetBaseline,
  onRoundsChange,
  onAnimateChange,
  onRunEpisode,
  onCancelEpisode,
  onJudgeProfileChange,
  onScore,
  onScoreAll,
  onCompareSelect,
  onSyncChange,
  onPlaybackCommand,
  onSelectEpisodeRound,
}: WorkspaceProps) {
  const copy = modeCopy(mode)
  const currentEmptyTitle = activeProfile
    ? copy.emptyTitle
    : 'Choose a model to begin'
  const currentEmptyDescription = activeProfile
    ? copy.emptyDescription
    : 'Open settings to add an OpenAI-compatible or Anthropic model profile.'
  const runningCount = Number(deleting)
    + Number(Boolean(pendingGeneration))
    + Number(episodeBusy)
  const canRunEpisode = episodeReadiness({
    profile: activeProfile,
    brief: prompt,
    runningCount,
  }).state === 'ready'
  return (
    <main className="workspace" id="workspace" inert={inert}>
      <PromptStrip
        mode={mode}
        prompt={prompt}
        deleting={deleting}
        onModeChange={onModeChange}
        onPromptChange={onPromptChange}
        onPersistPrompt={onPersistPrompt}
      />
      {mode === 'episode' && (
        <EpisodeBar
          rounds={rounds}
          animate={episodeAnimate}
          busy={episodeBusy}
          canRun={canRunEpisode}
          activeModelId={activeProfile?.modelId ?? ''}
          progress={episodeProgress}
          onRoundsChange={onRoundsChange}
          onAnimateChange={onAnimateChange}
          onLoadStarter={() => onPromptChange(copy.starterPrompt)}
          onRun={onRunEpisode}
          onCancel={onCancelEpisode}
        />
      )}
      <AppMessage error={error} notice={notice} onDismiss={onDismissMessage} />
      <div className="comparison-heading">
        <div className="comparison-title">
          <span className="prompt-number">02</span>
          <div>
            <p className="eyebrow">THE COMPARISON</p>
            <h2>Frame by frame.</h2>
          </div>
        </div>
        <ViewControls zoom={zoom} onZoomChange={onZoomChange} />
      </div>
      <div className="comparison-grid">
        <RunPanel
          title="BASELINE"
          record={baseline}
          emptyTitle="No baseline for this brief"
          emptyDescription="Generate an SVG you like, then explicitly save it as your visual reference."
          onCode={onCode}
          emptyProfileName={current?.profileName ?? activeProfile?.name}
          zoom={zoom}
        />
        <RunPanel
          title="CURRENT"
          record={current}
          busyRun={pendingGeneration}
          emptyTitle={currentEmptyTitle}
          emptyDescription={currentEmptyDescription}
          onCode={onCode}
          emptyProfileName={activeProfile?.name}
          zoom={zoom}
          onDelete={onDelete}
          deletePending={pendingDelete === current?.id}
          deleting={deleting}
          action={(
            <CurrentActions
              current={current}
              baseline={baseline}
              deleting={deleting}
              onSetBaseline={onSetBaseline}
            />
          )}
        />
      </div>
      <JudgePanel
        current={current}
        profiles={profiles}
        judgeProfileId={judgeProfileId}
        scores={scores}
        judgingIds={judgingIds}
        onJudgeProfileChange={onJudgeProfileChange}
        onScore={onScore}
        onScoreAll={onScoreAll}
      />
      {mode === 'episode' && (
        <EpisodeList
          episodes={episodes}
          activeEpisodeId={episodeProgress?.episodeId ?? null}
          onSelectRound={onSelectEpisodeRound}
        />
      )}
      <CompareLab
        profiles={profiles}
        compareProfileIds={compareProfileIds}
        left={compareRecords.left}
        right={compareRecords.right}
        leftScores={compareScores.left}
        rightScores={compareScores.right}
        sync={syncPlayback}
        leftCommand={leftCommand}
        rightCommand={rightCommand}
        onSelect={onCompareSelect}
        onSyncChange={onSyncChange}
        onCommand={onPlaybackCommand}
      />
      <footer className="workspace-footer">
        <span>FRAMES</span><span>EPISODES</span><span>JUDGED FAIRLY</span>
      </footer>
    </main>
  )
}

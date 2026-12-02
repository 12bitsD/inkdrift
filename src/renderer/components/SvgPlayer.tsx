import { useEffect, useMemo, useRef } from 'react'

export type PlaybackCommand = {
  type: 'play' | 'pause' | 'replay'
  seq: number
}

type SvgPlayerProps = {
  svg: string
  command: PlaybackCommand | null
  startPaused?: boolean
  title: string
}

// Plays a sanitized, persisted SVG inside a sandboxed same-origin blob
// iframe. SMIL is driven from the parent document via the SVG timing API,
// so no inline script ever enters the SVG markup itself: play resumes,
// pause freezes the current frame, replay seeks to 0 and resumes. Synced
// playback is the same command broadcast to every player.
//
// The sandbox keeps scripts disallowed even if the sanitizer is ever
// bypassed; allow-same-origin alone keeps the blob document same-origin so
// the parent can reach the SVG timing API. Scripts stay impossible.
export function SvgPlayer({
  svg,
  command,
  startPaused = false,
  title,
}: SvgPlayerProps) {
  const iframeRef = useRef<HTMLIFrameElement>(null)
  const latestCommand = useRef<PlaybackCommand | null>(null)
  const url = useMemo(
    () => URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' })),
    [svg],
  )
  useEffect(() => () => URL.revokeObjectURL(url), [url])

  const timing = (): SVGSVGElement | null => {
    const root = iframeRef.current?.contentDocument?.documentElement
    // The iframe has its own realm, so instanceof against the parent's
    // SVGSVGElement would fail; the node name is the honest check.
    return root?.nodeName === 'svg' ? root as unknown as SVGSVGElement : null
  }

  const apply = (element: SVGSVGElement, value: PlaybackCommand) => {
    if (value.type === 'pause') {
      element.pauseAnimations()
    } else if (value.type === 'play') {
      element.unpauseAnimations()
    } else {
      element.setCurrentTime(0)
      element.unpauseAnimations()
    }
  }

  useEffect(() => {
    if (command === null) {
      return
    }
    // Remember the newest command even before the frame has loaded; onLoad
    // replays it so early play/pause/replay clicks are never lost.
    latestCommand.current = command
    const element = timing()
    if (element !== null) {
      apply(element, command)
    }
  }, [command])

  return (
    <iframe
      ref={iframeRef}
      className="svg-player"
      title={title}
      src={url}
      sandbox="allow-same-origin"
      onLoad={() => {
        const element = timing()
        if (element === null) {
          return
        }
        const pending = latestCommand.current
        if (pending !== null) {
          apply(element, pending)
        } else if (startPaused) {
          element.pauseAnimations()
        }
      }}
    />
  )
}

import { keyChord, plural, translate, type Lang } from './i18n'
import type { Action, Desk, ErrorCode, Note, Snapshot, TargetKind } from './backend/types'

/** grey until shared, accent while shared, pulsing while the assistant works. */
export type Dot = 'idle' | 'shared' | 'working'

export type Tone = 'neutral' | 'active' | 'ok' | 'warn' | 'fail'

export interface Status {
  head: string
  line: string
  /** Why a control is off right now, where the line does not already say it. */
  reason: string | null
  dot: Dot
  badge: { label: string; tone: Tone }
}

type Verb = 'action' | 'now' | 'step'

/** What the assistant does, as a running sentence, a short present or a past step. */
export function actionText(lang: Lang, action: Action, verb: Verb = 'action'): string {
  if (action.kind === 'key') {
    return action.keys?.length ? translate(lang, `${verb}.keys`, { keys: keyChord(lang, action.keys) }) : translate(lang, `${verb}.key`)
  }
  return translate(lang, `${verb}.${action.kind}`)
}

/** The panel's lines about the share. The most pressing state gets the second line. */
export function status(lang: Lang, s: Snapshot, error: ErrorCode | null = s.error): Status {
  if (error === 'unreachable') {
    return {
      head: translate(lang, 'status.offlineHead'),
      line: translate(lang, 'status.offline'),
      reason: null,
      dot: 'idle',
      badge: { label: translate(lang, 'badge.offline'), tone: 'fail' },
    }
  }
  const head = s.target ? s.target.title : translate(lang, 'status.nothingChosen')
  const dot: Dot = !s.shared ? 'idle' : s.working ? 'working' : 'shared'
  return { head, line: line(lang, s), reason: reason(lang, s), dot, badge: badge(lang, s) }
}

function badge(lang: Lang, s: Snapshot): Status['badge'] {
  if (s.picking) return { label: translate(lang, 'badge.picking'), tone: 'neutral' }
  if (!s.shared) return { label: translate(lang, 'badge.notShared'), tone: 'neutral' }
  if (s.working) return { label: translate(lang, 'badge.working', { action: actionText(lang, s.working, 'now') }), tone: 'warn' }
  return { label: translate(lang, 'badge.live'), tone: 'active' }
}

function line(lang: Lang, s: Snapshot): string {
  const { target, pinboard } = s
  if (s.picking) return translate(lang, 'status.clickTarget')
  if (!target) return pinboard.waiting > 0 ? plural(lang, 'status.waiting', pinboard.waiting) : translate(lang, 'status.chooseTarget')
  if (s.shared && pinboard.open) return translate(lang, 'status.pinboardOn')
  if (s.shared && s.working) return actionText(lang, s.working)
  if (s.shared && pinboard.sent) {
    if (pinboard.fetched) return translate(lang, 'status.fetched')
    const { notes, approved } = pinboard.sent
    if (!approved) return plural(lang, 'status.sent', notes)
    return notes === 0 ? translate(lang, 'status.approved') : plural(lang, 'status.approvedWith', notes)
  }
  if (s.shared) return translate(lang, 'status.shared')
  return translate(lang, `status.${target.kind}Chosen`)
}

// Nothing chosen needs no reason: the line already asks for a choice, which is
// all Start and the pinboard wait for.
function reason(lang: Lang, s: Snapshot): string | null {
  if (s.shared) return s.working || s.pinboard.open ? null : translate(lang, 'reason.locked')
  if (s.target && !s.picking) return translate(lang, 'reason.pinboard')
  return null
}

/**
 * The one line a direction shows across the window while the share is live:
 * the pinboard and sent notes first, as in the status, and otherwise what goes
 * on in which share.
 */
export function liveLine(lang: Lang, s: Snapshot): string {
  const title = s.target?.title ?? ''
  if (s.pinboard.open || (s.pinboard.sent && !s.working)) return line(lang, s)
  if (s.working) return translate(lang, 'status.doing', { action: actionText(lang, s.working, 'now'), title })
  return translate(lang, 'status.live', { title })
}

export interface Control {
  disabled: boolean
  /** The bubble: what the control does, or why it is off. */
  title?: string
}

export interface Controls {
  pick: Record<TargetKind, Control>
  start: Control
  pinboard: Control
  /** Choosing again once something is chosen. */
  change: Control
}

const PICK_TIPS = { window: 'pick.windowTip', region: 'pick.regionTip', screen: 'pick.screenTip' } as const

export function controls(lang: Lang, s: Snapshot, error: ErrorCode | null = s.error): Controls {
  const offline = error === 'unreachable'
  const off = offline ? translate(lang, 'status.offlineHead') : null
  const pick = (kind: TargetKind): Control => {
    if (off) return { disabled: true, title: off }
    if (s.shared) return { disabled: true, title: translate(lang, 'pick.lockedTip') }
    return { disabled: s.picking && kind !== 'window', title: translate(lang, PICK_TIPS[kind]) }
  }
  return {
    pick: { window: pick('window'), region: pick('region'), screen: pick('screen') },
    start: { disabled: offline || !s.target || s.picking, title: off ?? (s.target ? undefined : translate(lang, 'status.chooseTarget')) },
    pinboard: { disabled: !s.shared, title: translate(lang, s.shared ? 'pinboard.tip' : 'pinboard.offTip') },
    change: { disabled: offline || s.shared || s.picking, title: off ?? translate(lang, s.shared ? 'pick.lockedTip' : 'share.changeTip') },
  }
}

export interface DeskView {
  label: string
  tone: Tone
  /** A sentence under the status while it needs one. */
  line?: string
  busy: boolean
}

export function deskView(lang: Lang, desk: Desk): DeskView {
  switch (desk.state) {
    case 'unsupported':
      return { label: translate(lang, 'desk.onlyWindows'), tone: 'neutral', line: translate(lang, 'desk.unsupported'), busy: false }
    case 'absent':
      return { label: translate(lang, 'desk.absent'), tone: 'neutral', busy: false }
    case 'settingUp':
      return { label: translate(lang, 'desk.settingUp'), tone: 'warn', line: translate(lang, 'desk.settingUpLine'), busy: true }
    case 'closed':
      return { label: translate(lang, 'desk.closed'), tone: 'neutral', busy: false }
    case 'opening':
      return { label: translate(lang, 'desk.opening'), tone: 'active', busy: true }
    case 'open':
      return { label: translate(lang, 'desk.open'), tone: 'ok', busy: false }
    case 'failed':
      return {
        label: translate(lang, 'desk.failed'),
        tone: 'fail',
        line: translate(lang, desk.reason === 'declined' ? 'desk.failedDeclined' : 'desk.failedUnknown'),
        busy: false,
      }
  }
}

/** What a note's row in the list says about the spot it points at. */
export function spotText(lang: Lang, note: Note): string {
  if (note.spots > 1) return translate(lang, 'note.spots', { count: note.spots })
  if (note.kind === 'drawing') return plural(lang, 'note.drawing', note.strokes ?? 1)
  return translate(lang, `note.${note.kind}`)
}

import { keyChord, plural, translate, type Lang } from './i18n'
import type { Action, Desk, Note, Snapshot } from './backend/types'

/** grey until shared, accent while shared, pulsing while the assistant works. */
export type Dot = 'idle' | 'shared' | 'working'

export interface Status {
  head: string
  line: string
  dot: Dot
}

export function actionText(lang: Lang, action: Action): string {
  if (action.kind === 'key') {
    return action.keys?.length ? translate(lang, 'action.keys', { keys: keyChord(lang, action.keys) }) : translate(lang, 'action.key')
  }
  return translate(lang, `action.${action.kind}`)
}

/** The panel's two lines about the share. The most pressing state gets the second line. */
export function status(lang: Lang, s: Snapshot): Status {
  const target = s.target
  const head = target ? target.title : translate(lang, 'status.nothingChosen')
  const dot: Dot = !s.shared ? 'idle' : s.working ? 'working' : 'shared'
  return { head, line: line(lang, s), dot }
}

function line(lang: Lang, s: Snapshot): string {
  const { target, pinboard } = s
  if (s.picking) return translate(lang, 'status.clickTarget')
  if (!target) return pinboard.waiting > 0 ? plural(lang, 'status.waiting', pinboard.waiting) : translate(lang, 'status.chooseTarget')
  if (s.shared && pinboard.open) return translate(lang, 'status.pinboardOn')
  if (s.shared && s.working) return translate(lang, 'status.doing', { action: actionText(lang, s.working) })
  if (s.shared && pinboard.sent) {
    if (pinboard.fetched) return translate(lang, 'status.fetched')
    const { notes, approved } = pinboard.sent
    if (!approved) return plural(lang, 'status.sent', notes)
    return notes === 0 ? translate(lang, 'status.approved') : plural(lang, 'status.approvedWith', notes)
  }
  if (s.shared) return translate(lang, 'status.shared')
  return translate(lang, `status.${target.kind}Chosen`)
}

export type Tone = 'neutral' | 'state' | 'ok' | 'warn' | 'fail'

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
      return { label: translate(lang, 'desk.unsupported'), tone: 'neutral', busy: false }
    case 'absent':
      return { label: translate(lang, 'desk.absent'), tone: 'neutral', busy: false }
    case 'settingUp':
      return { label: translate(lang, 'desk.settingUp'), tone: 'state', line: translate(lang, 'desk.settingUpLine'), busy: true }
    case 'closed':
      return { label: translate(lang, 'desk.closed'), tone: 'neutral', busy: false }
    case 'opening':
      return { label: translate(lang, 'desk.opening'), tone: 'state', busy: true }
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

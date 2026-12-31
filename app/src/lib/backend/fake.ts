import { deskAtRest, idleSnapshot, PEN_MAX, PEN_MIN, type Action, type Backend, type Click, type Note, type Snapshot, type Target, type TargetKind, type Tool } from './types'

// Plays the Rust core in a browser: realistic answers with realistic pauses,
// so every state of the panel can be reached and reviewed without the core.
// scenario() jumps straight to a named state.

export const SCENARIOS = [
  'empty',
  'waiting',
  'picking',
  'picked',
  'shared',
  'working',
  'pinboard',
  'editing',
  'list',
  'sent',
  'fetched',
  'approved',
  'error',
  'unreachable',
  'deskAbsent',
  'deskSettingUp',
  'deskClosed',
  'deskOpen',
  'deskShown',
  'deskFailed',
  'deskSignInFailed',
  'deskOpeningFailed',
  'deskLinux',
  'deskMissing',
  'deskUnsupported',
] as const
export type Scenario = (typeof SCENARIOS)[number]

export type Delay = (ms: number, run: () => void) => () => void

export interface FakeBackend extends Backend {
  scenario(name: Scenario): void
  /** Stands in for a click on the share with the pinboard's tool in hand. */
  placeSpot(): void
  current(): Snapshot
}

const realDelay: Delay = (ms, run) => {
  const id = setTimeout(run, ms)
  return () => clearTimeout(id)
}

const WINDOW: Target = { kind: 'window', title: 'Checkout page, Firefox', width: 1440, height: 900 }
const REGION: Target = { kind: 'region', title: 'Region 960 x 540', width: 960, height: 540 }
const SCREEN: Target = { kind: 'screen', title: 'Screen 1 (2560 x 1440)', width: 2560, height: 1440, screen: 1 }

const SAMPLE_NOTES: Note[] = [
  { id: 1, text: 'The Pay button jumps down when the toast shows up.', author: 'Sam', spots: [{ kind: 'mark', name: 'Pay, button' }], kind: 'mark' },
  { id: 2, text: 'This should say "Sign in", not "Login".', author: 'Sam', spots: [{ kind: 'pin' }], kind: 'pin' },
  { id: 3, text: 'Too much space between the price and the total.', author: 'Sam', spots: [{ kind: 'area' }, { kind: 'area' }], kind: 'area' },
]

// A plain sketch of a web page, so the preview has something to show.
const PREVIEW =
  'data:image/svg+xml;utf8,' +
  encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 200">
      <rect width="320" height="200" rx="6" fill="#f4f1ec"/>
      <rect width="320" height="22" rx="6" fill="#d9d4cc"/>
      <circle cx="12" cy="11" r="4" fill="#e0685c"/><circle cx="24" cy="11" r="4" fill="#e9b84c"/><circle cx="36" cy="11" r="4" fill="#62b26d"/>
      <rect x="60" y="6" width="200" height="10" rx="5" fill="#f4f1ec"/>
      <rect x="20" y="40" width="130" height="14" rx="3" fill="#3b3833"/>
      <rect x="20" y="64" width="180" height="8" rx="3" fill="#a59f96"/>
      <rect x="20" y="78" width="160" height="8" rx="3" fill="#a59f96"/>
      <rect x="20" y="104" width="130" height="64" rx="5" fill="#fff"/>
      <rect x="170" y="104" width="130" height="64" rx="5" fill="#fff"/>
      <rect x="30" y="116" width="70" height="8" rx="3" fill="#c9c3ba"/>
      <rect x="180" y="116" width="80" height="8" rx="3" fill="#c9c3ba"/>
      <rect x="196" y="176" width="104" height="16" rx="5" fill="#f2b33d"/>
    </svg>`,
  )

const WORK: Action[] = [{ kind: 'look' }, { kind: 'click' }, { kind: 'type' }, { kind: 'key', keys: ['ctrl', 's'] }, { kind: 'look' }]
// The sketch's yellow button, where the fake assistant clicks.
const BUTTON = { x: 0.775, y: 0.92 }

export function createFakeBackend(options: { version?: string; delay?: Delay; desk?: 'windows' | 'linux' | 'mac' } = {}): FakeBackend {
  const delay = options.delay ?? realDelay
  const { desk = 'windows' } = options
  const deskState = ({ windows: { state: 'absent' }, linux: { state: 'closed' }, mac: { state: 'unsupported' } } as const)[desk]
  let s: Snapshot = { ...idleSnapshot(options.version ?? '1.2.0'), desk: deskState, deskNeedsSetup: desk === 'windows', window: { tray: true, closeToTray: true, minimiseToTray: false } }
  const listeners = new Set<(snapshot: Snapshot) => void>()
  const pending = new Set<() => void>()
  let nextId = 4
  let clicks = 0

  function click(): Click {
    clicks += 1
    return { ...BUTTON, n: clicks }
  }

  function set(change: Partial<Snapshot> | ((now: Snapshot) => Partial<Snapshot>)): void {
    const part = typeof change === 'function' ? change(s) : change
    s = { ...s, ...part }
    for (const listener of listeners) listener(s)
  }

  function board(change: Partial<Snapshot['pinboard']>): void {
    set((now) => ({ pinboard: { ...now.pinboard, ...change } }))
  }

  function later(ms: number, run: () => void): void {
    const cancel = delay(ms, () => {
      pending.delete(cancel)
      run()
    })
    pending.add(cancel)
  }

  function cancelAll(): void {
    for (const cancel of pending) cancel()
    pending.clear()
  }

  function choose(target: Target): void {
    set({ picking: false, target, preview: PREVIEW, error: null })
    board({ notes: [], editing: null, sent: null, fetched: false, waiting: 0 })
  }

  function work(step = 0): void {
    if (!s.shared) return
    if (step >= WORK.length) {
      set({ working: null })
      return
    }
    const action = WORK[step]!
    set(action.kind === 'click' ? { working: action, clicked: click() } : { working: action })
    later(1400, () => work(step + 1))
  }

  function afterSend(): void {
    later(3000, () => {
      if (s.pinboard.sent) board({ fetched: true })
    })
  }

  const fake: FakeBackend = {
    kind: 'fake',
    current: () => s,
    load: async () => s,
    watch(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },

    async pick(kind: TargetKind) {
      if (s.shared) return
      if (kind === 'window') {
        set({ picking: true, error: null })
        later(1800, () => {
          if (s.picking) choose(WINDOW)
        })
        return
      }
      later(600, () => choose(kind === 'region' ? REGION : SCREEN))
    },
    async cancelPick() {
      set({ picking: false })
    },
    async startShare() {
      if (!s.target) return
      set({ shared: true, error: null })
      board({ sent: null, fetched: false })
      later(2000, () => work())
    },
    async stopShare() {
      cancelAll()
      set({ shared: false, working: null, clicked: null })
      board({ open: false, listOpen: false, editing: null, sent: null, fetched: false })
    },
    async dismissError() {
      set({ error: null })
    },

    async togglePinboard() {
      if (!s.shared) return
      const open = !s.pinboard.open
      board(open ? { open, sent: null, fetched: false, tool: s.pinboard.tool ?? 'mark' } : { open, listOpen: false, editing: null })
    },
    async setTool(tool: Tool) {
      board({ tool: s.pinboard.tool === tool ? null : tool })
    },
    async setBarColour(colour: string) {
      board({ colour })
    },
    async setPenWidth(width: number) {
      board({ penWidth: Math.min(PEN_MAX, Math.max(PEN_MIN, Math.round(width))) })
    },
    async resetBar() {},
    async toggleMarks() {
      board({ marksHidden: !s.pinboard.marksHidden })
    },
    async toggleNoteList() {
      board({ listOpen: !s.pinboard.listOpen })
    },
    async saveNote(id: number, text: string, author: string) {
      const editing = s.pinboard.editing
      if (!editing || editing.id !== id) return
      const saved = { ...editing, text, author }
      const known = s.pinboard.notes.some((n) => n.id === id)
      board({ editing: null, tool: null, notes: known ? s.pinboard.notes.map((n) => (n.id === id ? saved : n)) : [...s.pinboard.notes, saved] })
    },
    async deleteNote(id: number) {
      board({
        notes: s.pinboard.notes.filter((n) => n.id !== id),
        editing: s.pinboard.editing?.id === id ? null : s.pinboard.editing,
      })
    },
    async undoStroke(id: number) {
      const editing = s.pinboard.editing
      if (!editing || editing.id !== id || !editing.strokes) return
      board({ editing: { ...editing, strokes: Math.max(1, editing.strokes - 1) } })
    },
    async dropNote() {
      board({ editing: null })
    },
    async goToNote(id: number) {
      const note = s.pinboard.notes.find((n) => n.id === id)
      if (note) board({ editing: note, listOpen: false })
    },
    async sendNotes() {
      const count = s.pinboard.notes.length
      if (count === 0) return
      board({ notes: [], open: false, listOpen: false, editing: null, sent: { notes: count, approved: false }, fetched: false })
      afterSend()
    },
    async approve(withNotes: boolean) {
      const count = withNotes ? s.pinboard.notes.length : 0
      board({ notes: [], open: false, listOpen: false, editing: null, sent: { notes: count, approved: true }, fetched: false })
      afterSend()
    },
    async saveNotesFile() {},
    async setBarShape() {},
    async setCardShape() {},
    async legacyName() {
      return ''
    },
    async systemAccent() {
      return '#0078D7'
    },

    async setUpDesk() {
      if (s.desk.state !== 'absent' && (s.desk.state !== 'failed' || deskAtRest(s.desk))) return
      set({ desk: { state: 'settingUp' } })
      later(2500, () => set({ desk: { state: 'closed' } }))
    },
    async openDesk() {
      if (!deskAtRest(s.desk)) return
      set({ desk: { state: 'opening' } })
      later(1500, () => set({ desk: { state: 'open', shown: false } }))
    },
    async showDesk(visible: boolean) {
      if (s.desk.state === 'open') set({ desk: { state: 'open', shown: visible } })
    },
    async closeDesk() {
      if (s.desk.state === 'open') set({ desk: { state: 'closed' } })
    },
    async removeDesk() {
      if (deskAtRest(s.desk)) set({ desk: { state: 'absent' } })
    },

    checkForUpdate() {
      return new Promise((resolve) => later(1200, () => resolve(null)))
    },

    async setCloseToTray(on: boolean) {
      set((now) => ({ window: { ...now.window, closeToTray: on } }))
    },
    async setMinimiseToTray(on: boolean) {
      set((now) => ({ window: { ...now.window, minimiseToTray: on } }))
    },
    async minimise() {},
    async toggleMaximise() {
      return false
    },
    async close() {},
    async startDrag() {},
    async openUrl(url: string) {
      window.open(url, '_blank', 'noopener')
    },

    placeSpot() {
      if (!s.shared || !s.pinboard.open) return
      const tool = s.pinboard.tool
      if (!tool) return
      const kind = tool === 'pen' ? 'drawing' : tool
      board({ editing: { id: nextId++, text: '', author: '', spots: [{ kind }], kind, ...(kind === 'drawing' ? { strokes: 3 } : {}) } })
    },

    scenario(name: Scenario) {
      cancelAll()
      const base = { ...idleSnapshot(s.version), desk: s.desk, deskNeedsSetup: s.deskNeedsSetup }
      const shared = { ...base, target: WINDOW, preview: PREVIEW, shared: true }
      const open = { ...shared.pinboard, open: true, notes: SAMPLE_NOTES }
      switch (name) {
        case 'empty':
          return set(base)
        case 'waiting':
          return set({ ...base, pinboard: { ...base.pinboard, waiting: 3 } })
        case 'picking':
          return set({ ...base, picking: true })
        case 'picked':
          return set({ ...base, target: WINDOW, preview: PREVIEW })
        case 'shared':
          return set(shared)
        case 'working':
          return set({ ...shared, working: { kind: 'type' }, clicked: click() })
        case 'pinboard':
          return set({ ...shared, pinboard: open })
        case 'editing':
          return set({ ...shared, pinboard: { ...open, editing: { id: nextId++, text: '', author: 'Sam', spots: [{ kind: 'drawing' }], kind: 'drawing', strokes: 2 } } })
        case 'list':
          return set({ ...shared, pinboard: { ...open, listOpen: true } })
        case 'sent':
          return set({ ...shared, pinboard: { ...shared.pinboard, sent: { notes: 3, approved: false } } })
        case 'fetched':
          return set({ ...shared, pinboard: { ...shared.pinboard, sent: { notes: 3, approved: false }, fetched: true } })
        case 'approved':
          return set({ ...shared, pinboard: { ...shared.pinboard, sent: { notes: 0, approved: true } } })
        case 'error':
          return set({ ...base, error: 'windowClosed' })
        case 'unreachable':
          return set({ ...base, error: 'unreachable' })
        case 'deskAbsent':
          return set({ desk: { state: 'absent' }, deskNeedsSetup: true })
        case 'deskSettingUp':
          return set({ desk: { state: 'settingUp' }, deskNeedsSetup: true })
        case 'deskClosed':
          return set({ desk: { state: 'closed' } })
        case 'deskOpen':
          return set({ desk: { state: 'open', shown: false } })
        case 'deskShown':
          return set({ desk: { state: 'open', shown: true } })
        case 'deskFailed':
          return set({ desk: { state: 'failed', reason: 'declined' }, deskNeedsSetup: true })
        case 'deskSignInFailed':
          return set({ desk: { state: 'failed', reason: 'signIn' }, deskNeedsSetup: true })
        case 'deskOpeningFailed':
          return set({ desk: { state: 'failed', reason: 'opening' } })
        case 'deskUnsupported':
          return set({ desk: { state: 'unsupported' }, deskNeedsSetup: false })
        case 'deskLinux':
          return set({ desk: { state: 'closed' }, deskNeedsSetup: false })
        case 'deskMissing':
          return set({ desk: { state: 'missing', program: 'Xvfb' }, deskNeedsSetup: false })
      }
    },
  }
  return fake
}

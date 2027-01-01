// The one contract between the panel and whatever drives it: the Rust core
// through Tauri, or the fake that lets the panel run in a plain browser.

export type TargetKind = 'window' | 'region' | 'screen'

export interface Target {
  kind: TargetKind
  /** The window's title, or the backend's name for a region or a screen. */
  title: string
  width: number
  height: number
  /** Counted from 1, for a whole screen. */
  screen?: number
}

/** What the assistant is doing in the share right now. */
export type Action =
  | { kind: 'look' }
  | { kind: 'click' }
  | { kind: 'rightClick' }
  | { kind: 'doubleClick' }
  | { kind: 'scroll' }
  | { kind: 'type' }
  | { kind: 'key'; keys?: string[] }

/** Where the assistant clicked last, as fractions of the share. `n` counts
 *  the clicks, so a second one on the same spot shows as new. */
export interface Click {
  x: number
  y: number
  n: number
}

export type Tool = 'mark' | 'pin' | 'area' | 'pen'

export type SpotKind = 'mark' | 'pin' | 'area' | 'drawing'

export interface Spot {
  kind: SpotKind
  /** What the share calls the marked element, in the person's words. */
  name?: string
}

export interface Note {
  id: number
  text: string
  author: string
  spots: Spot[]
  /** What the first spot is, which names the note in the list. */
  kind: SpotKind
  /** For a drawing, its strokes. */
  strokes?: number
}

export interface Sent {
  notes: number
  approved: boolean
}

export interface Pinboard {
  open: boolean
  /** The tool in hand, null while every one is put down. */
  tool: Tool | null
  /** Whether the bar stands in the lower half of the screen, so what it opens goes up. */
  low: boolean
  /** The name the core keeps for the bar's colour, '' for grey. */
  colour: string
  /** In the share's own pixels, 1 to 24. */
  penWidth: number
  notes: Note[]
  listOpen: boolean
  /** Whether the marks of the saved notes are off the share for now. */
  marksHidden: boolean
  /** The note being written, until it is saved or dropped. */
  editing: Note | null
  /** What went out last, until the share ends. */
  sent: Sent | null
  /** Whether the assistant has picked up what went out. */
  fetched: boolean
  /** Notes left from the last session, which come back with the same share. */
  waiting: number
}

export type Desk =
  | { state: 'unsupported' }
  /** It needs a program that is not installed. */
  | { state: 'missing'; program: string }
  | { state: 'absent' }
  | { state: 'settingUp' }
  | { state: 'closed' }
  | { state: 'opening' }
  /** shown: the person has its window on the screen. */
  | { state: 'open'; shown: boolean }
  | { state: 'failed'; reason: DeskFailure }

/** declined: the Windows prompt was turned down. signIn: the password was
 *  wrong. opening: the desk did not open for another reason. After both it is
 *  still set up and can be opened again. */
export type DeskFailure = 'declined' | 'signIn' | 'opening' | 'unknown'

/** Whether the desk is not open but can be opened. That finds out whether a
 *  missing program came. */
export function deskAtRest(desk: Desk): boolean {
  return desk.state === 'closed' || desk.state === 'missing' || (desk.state === 'failed' && (desk.reason === 'signIn' || desk.reason === 'opening'))
}

/** Where the panel goes when the person closes or minimises it. */
export interface PanelWindow {
  /** Whether there is an icon in the notification area to come back from. */
  tray: boolean
  closeToTray: boolean
  minimiseToTray: boolean
}

export type ErrorCode = 'windowClosed' | 'capture' | 'unreachable'

/** The system the own desk runs on. Only on Windows it is set up before it opens. */
export type DeskOn = 'windows' | 'linux' | 'mac'

export interface Snapshot {
  version: string
  picking: boolean
  target: Target | null
  shared: boolean
  working: Action | null
  clicked: Click | null
  pinboard: Pinboard
  desk: Desk
  deskOn: DeskOn
  window: PanelWindow
  error: ErrorCode | null
  /** A small picture of the share, as a URL the page can show. */
  preview: string | null
  /** The permissions macOS still waits for, only where some are missing. */
  missing?: { screen: boolean; input: boolean }
}

export interface Backend {
  readonly kind: 'tauri' | 'fake'
  load(): Promise<Snapshot>
  /** Calls back with every new snapshot. Hands back the way to stop. */
  watch(listener: (snapshot: Snapshot) => void): () => void

  pick(kind: TargetKind): Promise<void>
  cancelPick(): Promise<void>
  startShare(): Promise<void>
  stopShare(): Promise<void>
  dismissError(): Promise<void>

  togglePinboard(): Promise<void>
  /** Takes a tool in hand, or puts it down when it is the one in hand. */
  setTool(tool: Tool): Promise<void>
  setBarColour(colour: string): Promise<void>
  setPenWidth(width: number): Promise<void>
  /** Puts a dragged bar back at the bottom of the share. */
  resetBar(): Promise<void>
  toggleNoteList(): Promise<void>
  toggleMarks(): Promise<void>
  saveNote(id: number, text: string, author: string): Promise<void>
  deleteNote(id: number): Promise<void>
  undoStroke(id: number): Promise<void>
  dropNote(): Promise<void>
  goToNote(id: number): Promise<void>
  sendNotes(): Promise<void>
  approve(withNotes: boolean): Promise<void>
  saveNotesFile(): Promise<void>
  /** The boxes the pinboard's bar draws, in its window's pixels. Everywhere
   *  else the window lets the mouse through to the share. While a button is
   *  `held` the bar may be on its way somewhere else. */
  setBarShape(solids: Solid[], held: boolean): Promise<void>
  /** The boxes the note card's window draws, the card itself first, so the
   *  core can place the card and let the mouse through everywhere else. */
  setCardShape(solids: Solid[], held: boolean): Promise<void>
  /** The name 1.x put on new notes, '' where it kept none. */
  legacyName(): Promise<string>
  /** The accent Windows is set to, null where the page can read the system's colour itself. */
  systemAccent(): Promise<string | null>

  setUpDesk(): Promise<void>
  openDesk(): Promise<void>
  showDesk(visible: boolean): Promise<void>
  closeDesk(): Promise<void>
  removeDesk(): Promise<void>

  /** The newer version when there is one. */
  checkForUpdate(): Promise<string | null>

  /** The language for what the program says outside the page. */
  setLanguage(code: string): Promise<void>
  setCloseToTray(on: boolean): Promise<void>
  setMinimiseToTray(on: boolean): Promise<void>
  minimise(): Promise<void>
  toggleMaximise(): Promise<boolean>
  close(): Promise<void>
  startDrag(): Promise<void>
  openUrl(url: string): Promise<void>
}

export interface Solid {
  x: number
  y: number
  width: number
  height: number
}

export const PEN_MIN = 1
export const PEN_MAX = 24

export function idleSnapshot(version: string): Snapshot {
  return {
    version,
    picking: false,
    target: null,
    shared: false,
    working: null,
    clicked: null,
    pinboard: {
      open: false,
      tool: 'mark',
      low: true,
      colour: 'blue',
      penWidth: 5,
      notes: [],
      listOpen: false,
      marksHidden: false,
      editing: null,
      sent: null,
      fetched: false,
      waiting: 0,
    },
    desk: { state: 'absent' },
    deskOn: 'windows',
    window: { tray: false, closeToTray: true, minimiseToTray: false },
    error: null,
    preview: null,
  }
}

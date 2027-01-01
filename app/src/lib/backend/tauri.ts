import type { Backend, Snapshot, Solid, TargetKind, Tool } from './types'

// The Rust side registers one command per call below and sends every new
// snapshot as the STATE_EVENT. The names are the contract with src-tauri.
export const STATE_EVENT = 'knightsight://state'

export type Invoke = <T>(command: string, args?: Record<string, unknown>) => Promise<T>
export type Listen = <T>(event: string, handler: (event: { payload: T }) => void) => Promise<() => void>

export interface WindowControls {
  toggleMaximize(): Promise<void>
  isMaximized(): Promise<boolean>
  close(): Promise<void>
  startDragging(): Promise<void>
}

export function createTauriBackend(invoke: Invoke, listen: Listen, win: WindowControls): Backend {
  const call = (command: string, args?: Record<string, unknown>) => invoke<void>(command, args)
  return {
    kind: 'tauri',
    load: () => invoke<Snapshot>('snapshot'),
    watch(listener) {
      let stop: (() => void) | null = null
      let stopped = false
      void listen<Snapshot>(STATE_EVENT, (event) => listener(event.payload)).then((unlisten) => {
        if (stopped) unlisten()
        else stop = unlisten
      })
      return () => {
        stopped = true
        stop?.()
      }
    },

    pick: (kind: TargetKind) => call('pick_target', { kind }),
    cancelPick: () => call('cancel_pick'),
    startShare: () => call('start_share'),
    stopShare: () => call('stop_share'),
    dismissError: () => call('dismiss_error'),

    togglePinboard: () => call('toggle_pinboard'),
    setTool: (tool: Tool) => call('set_tool', { tool }),
    setBarColour: (colour: string) => call('set_bar_colour', { colour }),
    setPenWidth: (width: number) => call('set_pen_width', { width }),
    resetBar: () => call('reset_bar'),
    toggleNoteList: () => call('toggle_note_list'),
    toggleMarks: () => call('toggle_marks'),
    saveNote: (id: number, text: string, author: string) => call('save_note', { id, text, author }),
    deleteNote: (id: number) => call('delete_note', { id }),
    undoStroke: (id: number) => call('undo_stroke', { id }),
    dropNote: () => call('drop_note'),
    goToNote: (id: number) => call('go_to_note', { id }),
    sendNotes: () => call('send_notes'),
    approve: (withNotes: boolean) => call('approve', { withNotes }),
    saveNotesFile: () => call('save_notes_file'),
    setBarShape: (solids: Solid[], held: boolean) => call('set_bar_shape', { solids, held }),
    setCardShape: (solids: Solid[], held: boolean) => call('set_card_shape', { solids, held }),
    legacyName: () => invoke<string>('legacy_name'),
    systemAccent: () => invoke<string | null>('system_accent'),

    setUpDesk: () => call('set_up_desk'),
    openDesk: () => call('open_desk'),
    showDesk: (visible: boolean) => call('show_desk', { visible }),
    closeDesk: () => call('close_desk'),
    removeDesk: () => call('remove_desk'),

    checkForUpdate: () => invoke<string | null>('check_for_update'),

    setLanguage: (code: string) => call('set_language', { code }),
    setCloseToTray: (on: boolean) => call('set_close_to_tray', { on }),
    setMinimiseToTray: (on: boolean) => call('set_minimise_to_tray', { on }),
    minimise: () => call('minimise'),
    async toggleMaximise() {
      await win.toggleMaximize()
      return win.isMaximized()
    },
    close: () => win.close(),
    startDrag: () => win.startDragging(),
    openUrl: (url: string) => call('open_url', { url }),
  }
}

export async function connectTauri(): Promise<Backend> {
  const [{ invoke }, { listen }, { getCurrentWindow }] = await Promise.all([
    import('@tauri-apps/api/core'),
    import('@tauri-apps/api/event'),
    import('@tauri-apps/api/window'),
  ])
  return createTauriBackend(invoke, listen, getCurrentWindow())
}

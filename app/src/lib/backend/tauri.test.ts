import { describe, expect, it, vi } from 'vitest'
import { createTauriBackend, STATE_EVENT, type Invoke, type Listen, type WindowControls } from './tauri'
import { idleSnapshot, type Snapshot } from './types'

function setup() {
  const invoke = vi.fn(async () => undefined) as unknown as Invoke & ReturnType<typeof vi.fn>
  let handler: ((event: { payload: Snapshot }) => void) | null = null
  const unlisten = vi.fn()
  const listen = vi.fn(async (_event: string, h: (event: { payload: Snapshot }) => void) => {
    handler = h
    return unlisten
  }) as unknown as Listen & ReturnType<typeof vi.fn>
  const win: WindowControls = {
    toggleMaximize: vi.fn(async () => {}),
    isMaximized: vi.fn(async () => true),
    close: vi.fn(async () => {}),
    startDragging: vi.fn(async () => {}),
  }
  const backend = createTauriBackend(invoke, listen, win)
  return { backend, invoke, listen, unlisten, win, emit: (s: Snapshot) => handler?.({ payload: s }) }
}

describe('tauri backend', () => {
  it('calls the commands src-tauri registers, with their arguments', async () => {
    const { backend, invoke } = setup()
    await backend.load()
    await backend.pick('screen')
    await backend.setTool('pen')
    await backend.saveNote(4, 'Move this up', 'Sam')
    await backend.approve(true)
    await backend.setUpDesk()
    await backend.showDesk(true)
    await backend.setBarShape([{ x: 0, y: 0, width: 600, height: 56 }], false)
    await backend.setCardShape([{ x: 16, y: 16, width: 464, height: 280 }], false)
    await backend.legacyName()
    await backend.systemAccent()
    await backend.setCloseToTray(false)
    await backend.minimise()
    await backend.openUrl('https://example.org')
    expect(invoke.mock.calls).toEqual([
      ['snapshot'],
      ['pick_target', { kind: 'screen' }],
      ['set_tool', { tool: 'pen' }],
      ['save_note', { id: 4, text: 'Move this up', author: 'Sam' }],
      ['approve', { withNotes: true }],
      ['set_up_desk', undefined],
      ['show_desk', { visible: true }],
      ['set_bar_shape', { solids: [{ x: 0, y: 0, width: 600, height: 56 }], held: false }],
      ['set_card_shape', { solids: [{ x: 16, y: 16, width: 464, height: 280 }], held: false }],
      ['legacy_name'],
      ['system_accent'],
      ['set_close_to_tray', { on: false }],
      ['minimise', undefined],
      ['open_url', { url: 'https://example.org' }],
    ])
  })

  it('passes on every snapshot the core sends', async () => {
    const { backend, listen, emit } = setup()
    const seen: Snapshot[] = []
    backend.watch((s) => seen.push(s))
    await Promise.resolve()
    expect(listen.mock.calls[0]?.[0]).toBe(STATE_EVENT)
    emit(idleSnapshot('1.2.0'))
    expect(seen).toHaveLength(1)
  })

  it('stops listening even when stopped before the listener is ready', async () => {
    const { backend, unlisten } = setup()
    const stop = backend.watch(() => {})
    stop()
    await Promise.resolve()
    await Promise.resolve()
    expect(unlisten).toHaveBeenCalledOnce()
  })

  it('reports the window state after maximising', async () => {
    const { backend, win } = setup()
    expect(await backend.toggleMaximise()).toBe(true)
    expect(win.toggleMaximize).toHaveBeenCalledOnce()
  })

  it('hands a failed command back to the caller', async () => {
    const { backend, invoke } = setup()
    invoke.mockRejectedValueOnce(new Error('not wired'))
    await expect(backend.startShare()).rejects.toThrow('not wired')
  })
})

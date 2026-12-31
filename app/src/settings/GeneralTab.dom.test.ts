// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Backend, PanelWindow } from '../lib/backend/types'
import { setLang } from '../lib/locale.svelte'
import GeneralTab from './GeneralTab.svelte'

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver

let tab: ReturnType<typeof mount> | undefined
const backend = { setCloseToTray: vi.fn(async () => {}), setMinimiseToTray: vi.fn(async () => {}) }

function show(panel: PanelWindow) {
  tab = mount(GeneralTab, { target: document.body, props: { panel, act: (call) => void call(backend as unknown as Backend) } })
  flushSync()
}

const toggle = (label: string) => document.querySelector<HTMLElement>(`[role="switch"][aria-label="${label}"]`)!

beforeEach(() => {
  localStorage.clear()
  vi.clearAllMocks()
  setLang('en')
})

afterEach(() => {
  if (tab) unmount(tab)
  tab = undefined
  document.body.replaceChildren()
  history.replaceState(null, '', '/')
})

describe('window settings', () => {
  it('show where the window goes and hand a change to the core', () => {
    show({ tray: true, closeToTray: true, minimiseToTray: false })
    const close = toggle('Close to the notification area')
    const minimise = toggle('Minimize to the notification area')
    expect([close, minimise].map((el) => el.getAttribute('aria-checked'))).toEqual(['true', 'false'])
    close.click()
    minimise.click()
    expect(backend.setCloseToTray).toHaveBeenCalledWith(false)
    expect(backend.setMinimiseToTray).toHaveBeenCalledWith(true)
  })

  it('leave minimizing to a desktop that draws the title bar', () => {
    history.replaceState(null, '', '/?frame=system')
    show({ tray: true, closeToTray: true, minimiseToTray: false })
    expect(toggle('Close to the notification area')).not.toBeNull()
    expect(toggle('Minimize to the notification area')).toBeNull()
  })

  it('refuse a change on a desktop without a tray', () => {
    show({ tray: false, closeToTray: true, minimiseToTray: true })
    const close = toggle('Close to the notification area')
    expect(close.getAttribute('aria-checked')).toBe('false')
    close.click()
    expect(backend.setCloseToTray).not.toHaveBeenCalled()
  })
})

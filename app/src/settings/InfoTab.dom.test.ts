// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Backend } from '../lib/backend/types'
import { setLang } from '../lib/locale.svelte'
import InfoTab from './InfoTab.svelte'

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver

let opened: string[]
let panel: ReturnType<typeof mount> | undefined

function show(): HTMLElement {
  const settings = document.createElement('div')
  settings.className = 'settings'
  document.body.append(settings)
  const backend = { openUrl: async (url: string) => void opened.push(url) } as unknown as Backend
  panel = mount(InfoTab, { target: settings, props: { version: '1.2.0', backend, act: (call) => void call(backend) } })
  flushSync()
  return settings
}

const card = (name: string) => document.querySelector<HTMLElement>(`[data-glim="${name}"]`)!
const button = (within: ParentNode, label: string) => within.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`)

function press(el: HTMLElement | null) {
  expect(el).toBeTruthy()
  el!.click()
  flushSync()
}

function escape() {
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
  flushSync()
}

beforeEach(() => {
  opened = []
  setLang('en')
})

afterEach(() => {
  if (panel) unmount(panel)
  panel = undefined
  document.body.replaceChildren()
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__
  vi.restoreAllMocks()
  vi.useRealTimers()
})

describe('the Info tab', () => {
  it('stands in four cards: Version, Components, Help and About', () => {
    show()
    const cards = [...document.querySelectorAll('[data-glim^="Info"][data-glim$="Card"]')].map((c) => c.getAttribute('data-glim'))
    expect(cards).toEqual(['InfoVersionCard', 'InfoComponentsCard', 'InfoHelpCard', 'InfoAboutCard'])
  })

  it('names the app in the Version card and its parts in the Components card', () => {
    show()
    expect(card('InfoVersionCard').querySelector('.glim-version-app')?.textContent).toBe('KnightSight')
    const parts = [...card('InfoComponentsCard').querySelectorAll('.glim-version-part')].map((p) => p.textContent)
    expect(parts).toEqual(['KnightSight MCP', 'GlimStone'])
  })

  it('reaches the issues and Discord through the backend', () => {
    show()
    const help = card('InfoHelpCard')
    press(button(help, 'GitHub'))
    press(button(help, 'Discord'))
    expect(opened).toEqual(['https://github.com/junkerderprovinz/knightsight/issues', 'https://discord.gg/XpMW5dgVRa'])
  })

  it('offers no mail, manual or bug report in the Help card', () => {
    show()
    const help = card('InfoHelpCard')
    expect(help.querySelectorAll('button')).toHaveLength(2)
    expect(help.textContent).toContain('Problems, wishes or suggestions?')
    expect(help.textContent).not.toMatch(/mail|manual|bug report/i)
  })

  it('tells the story of KnightSight and offers coffee, PayPal and crypto', () => {
    show()
    const about = card('InfoAboutCard')
    expect(about.textContent).toContain('I forge KnightSight all on my own')
    expect(about.textContent).toContain('If KnightSight serves you well')
    expect(about.textContent).not.toContain('ArrowLoop')
    for (const label of ['Buy me a coffee', 'PayPal', 'Crypto']) expect(button(about, label), label).toBeTruthy()
  })

  it.each([
    ['coffee', 'Buy me a coffee', 'CoffeeDialog'],
    ['crypto', 'Crypto', 'CryptoDonateDialog'],
    ['PayPal', 'PayPal', 'PaypalDialog'],
  ])('draws the %s window in the body, outside the settings, and closes it on Escape', (_, label, dialog) => {
    const settings = show()
    press(button(card('InfoAboutCard'), label))
    const window = document.querySelector(`[data-glim="${dialog}"]`)
    expect(window).toBeTruthy()
    expect(settings.contains(window)).toBe(false)
    expect(document.activeElement).toBe(window)
    escape()
    expect(document.querySelector(`[data-glim="${dialog}"]`)).toBeNull()
  })

  it('keeps the PayPal window inside the Tauri shell on Windows, where its popup works', () => {
    ;(window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {}
    vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(
      'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0',
    )
    show()
    press(button(card('InfoAboutCard'), 'PayPal'))
    expect(document.querySelector('[data-glim="PaypalDialog"]')).toBeTruthy()
    expect(opened).toEqual([])
  })

  it.each([
    ['macOS', 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)'],
    ['Linux', 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko)'],
  ])("opens PayPal's donation page inside the Tauri shell on %s", (_, userAgent) => {
    ;(window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {}
    vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(userAgent)
    show()
    press(button(card('InfoAboutCard'), 'PayPal'))
    expect(document.querySelector('[data-glim="PaypalDialog"]')).toBeNull()
    expect(opened).toEqual(['https://www.paypal.com/donate/?hosted_button_id=76FVV52TKXTUS'])
  })

  it('takes a typed PayPal amount in the last segment', () => {
    show()
    press(button(card('InfoAboutCard'), 'PayPal'))
    const paypal = card('PaypalDialog')
    expect(paypal.querySelector('input')).toBeNull()
    press(paypal.querySelector('[data-sel-id="other"]'))
    const field = paypal.querySelector('input')!
    field.value = 'a lot'
    field.dispatchEvent(new Event('input', { bubbles: true }))
    flushSync()
    expect(field.getAttribute('aria-invalid')).toBe('true')
    field.value = '7,50'
    field.dispatchEvent(new Event('input', { bubbles: true }))
    flushSync()
    expect(field.getAttribute('aria-invalid')).toBe('false')
  })

  it('copies the shown address and says so on the button for a moment', async () => {
    vi.useFakeTimers()
    const writeText = vi.fn(() => Promise.resolve())
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    Object.defineProperty(window, 'isSecureContext', { value: true, configurable: true })
    show()
    press(button(card('InfoAboutCard'), 'Crypto'))
    const crypto = card('CryptoDonateDialog')
    press([...crypto.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Copy')!)
    await vi.advanceTimersByTimeAsync(0)
    flushSync()
    expect(writeText).toHaveBeenCalledWith('bc1q078lt57t4n5zq5md3knz3ythum0w78zmjw5eda')
    expect(crypto.textContent).toContain('Copied')
    await vi.advanceTimersByTimeAsync(2000)
    flushSync()
    expect(crypto.textContent).not.toContain('Copied')
  })
})

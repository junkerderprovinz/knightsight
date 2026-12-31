// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { RAINBOW, applyRainbow, rainbowState, setSystemAccent } from '@glimstone/core/appearance'
import { setLang } from '../lib/locale.svelte'
import { applyTheme, look } from '../lib/look.svelte'
import LookTab from './LookTab.svelte'

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver

globalThis.matchMedia ??= ((media: string) => ({ media, matches: false, addEventListener() {}, removeEventListener() {} })) as unknown as typeof matchMedia

let tab: ReturnType<typeof mount> | undefined

function show() {
  tab = mount(LookTab, { target: document.body })
  flushSync()
}

function press(el: Element | null | undefined) {
  expect(el).toBeTruthy()
  ;(el as HTMLElement).click()
  flushSync()
}

const labels = (card: number) => [...document.querySelectorAll('[data-glim="Card"]')[card]!.querySelectorAll('.glim-field-row-label')].map((l) => l.textContent?.trim())
const toggle = (label: string) => document.querySelector<HTMLElement>(`[role="switch"][aria-label="${label}"]`)
const stored = () => JSON.parse(localStorage.getItem('glim-appearance') ?? '{}')
const root = document.documentElement

beforeEach(() => {
  localStorage.clear()
  setLang('en')
  Object.assign(look, { theme: 'system', shape: 'soft', light: 'edge', motion: 'subtle', accent: '', tone: '', toneStrength: 'soft', disco: false })
  applyTheme('system')
  applyRainbow({ on: false, reactive: false, rotate: false, seed: 0, palette: [...RAINBOW] })
})

afterEach(() => {
  if (tab) unmount(tab)
  tab = undefined
  setSystemAccent(undefined)
  document.body.replaceChildren()
  vi.useRealTimers()
})

describe('the Look tab', () => {
  it('puts OLED and the strength of the ground tone right under the theme', () => {
    show()
    expect(labels(0).slice(0, 5)).toEqual(['Language', 'Theme', 'OLED', 'Ground tone', 'Shape'])
  })

  it('turns the dark look black', () => {
    show()
    press(toggle('OLED'))
    expect(root.hasAttribute('data-oled')).toBe(true)
    press(toggle('OLED'))
    expect(root.hasAttribute('data-oled')).toBe(false)
  })

  it('refuses OLED while Light is chosen', () => {
    show()
    press(document.querySelector('[data-sel-id="light"]'))
    press(toggle('OLED'))
    expect(root.hasAttribute('data-oled')).toBe(false)
    expect(document.body.textContent).toContain('Only with Dark or System. Light is chosen above.')
  })

  it('keeps the ground tone and its strength', () => {
    show()
    press(document.querySelector('[data-glim="ToneChoice"] [role="radio"]:nth-child(3)'))
    press(document.querySelector('[data-sel-id="strong"]'))
    expect(stored().tone).toMatch(/^#[0-9a-f]{6}$/i)
    expect(stored().toneStrength).toBe('strong')
    expect(root.getAttribute('data-tone')).toBe('strong')
  })
})

describe('the colours', () => {
  it('show the accent, the ground tone and the rainbow, and more once the rainbow is on', () => {
    show()
    expect(labels(1)).toEqual(['Accent', 'Ground tone', 'Rainbow'])
    press(toggle('Rainbow'))
    expect(labels(1)).toEqual(['Accent', 'Ground tone', 'Rainbow', 'Color on hover', 'Rotate colors', 'Rainbow colors'])
  })

  it('offer the color of the system where there is one', () => {
    show()
    expect(document.querySelector('.glim-accent-system')).toBeNull()
    setSystemAccent('#0078D7')
    flushSync()
    press(document.querySelector('.glim-accent-system'))
    expect(stored().accent).toBe('system')
  })

  it('rest the accent while the rainbow is on', () => {
    show()
    press(toggle('Rainbow'))
    // jsdom has no inert, so the property Svelte sets never becomes an attribute here.
    expect(document.querySelector('[data-glim="AccentChoice"]')!.parentElement!.inert).toBe(true)
    expect(document.querySelector('[data-glim="ToneChoice"]')!.parentElement!.inert).toBeFalsy()
  })

  it('put the original palette back', () => {
    const own = [...RAINBOW]
    own[0] = '#123456'
    applyRainbow({ on: true, palette: own })
    show()
    expect(document.querySelectorAll('.palette button[data-tip^="#"]')).toHaveLength(RAINBOW.length)
    press(document.querySelector('button[aria-label="Back to the original colors"]'))
    expect(rainbowState().palette).toEqual(RAINBOW)
    expect(rainbowState().on).toBe(true)
  })

  it('open the color picker on a color of the palette', () => {
    applyRainbow({ on: true })
    show()
    press(document.querySelector('.palette button[data-tip^="#"]'))
    expect(document.querySelector('.glim-picker, [data-glim="ColorPicker"]')).toBeTruthy()
  })

  it('start one color further on once they rotate', () => {
    applyRainbow({ on: true })
    show()
    press(toggle('Rotate colors'))
    expect(rainbowState()).toMatchObject({ on: true, rotate: true, seed: 1 })
  })

  it('let the rainbow dance after five quick turns', () => {
    show()
    expect(toggle('Disco')).toBeNull()
    for (let i = 0; i < 9; i++) press(toggle('Rainbow'))
    expect(toggle('Disco')?.getAttribute('aria-checked')).toBe('true')
    press(toggle('Disco'))
    expect(toggle('Disco')?.getAttribute('aria-checked')).toBe('false')
  })
})

describe('hidden levels', () => {
  it.each([
    ['square', 'leaf', 'shape'],
    ['wild', 'storm', 'motion'],
    ['glow', 'stone', 'light'],
  ] as const)('five taps on %s find %s', (from, found, axis) => {
    show()
    expect(document.querySelector(`[data-sel-id="${found}"]`)).toBeNull()
    for (let i = 0; i < 6; i++) press(document.querySelector(`[data-sel-id="${from}"]`))
    expect(look[axis]).toBe(found)
    expect(document.querySelector(`[data-sel-id="${found}"]`)).toBeTruthy()
  })
})

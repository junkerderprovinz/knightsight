// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import { drawsTitleBar, takeView } from './view'

beforeAll(() => {
  // jsdom resolves no custom properties, so the ground gets a plain colour.
  const style = document.createElement('style')
  style.textContent = readFileSync('src/style.css', 'utf8').replaceAll('var(--stone-ground)', 'rgb(1, 2, 3)')
  document.head.append(style)
})

const ground = () => getComputedStyle(document.body).backgroundColor

describe('the page view', () => {
  it('is the bar when the address asks for it', () => {
    expect(takeView('?view=bar')).toBe('bar')
  })

  it('is the note card when the address asks for it', () => {
    expect(takeView('?view=card')).toBe('card')
  })

  it('is the panel for any other address', () => {
    expect(takeView('?view=board')).toBe('panel')
    expect(takeView('')).toBe('panel')
  })

  it('leaves the bar window see-through', () => {
    takeView('?view=bar')
    expect(['transparent', 'rgba(0, 0, 0, 0)']).toContain(ground())
  })

  it('leaves the note card window see-through', () => {
    takeView('?view=card')
    expect(['transparent', 'rgba(0, 0, 0, 0)']).toContain(ground())
  })

  it('gives the panel its ground', () => {
    takeView('')
    expect(ground()).toBe('rgb(1, 2, 3)')
  })
})

describe("the panel's title bar", () => {
  const linux = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15'
  const mac = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)'

  it("is the page's own where the shell says nothing", () => {
    expect(drawsTitleBar('', linux)).toBe(true)
  })

  it('is left to the desktop where the shell says it draws one', () => {
    expect(drawsTitleBar('?frame=system', linux)).toBe(false)
  })

  it("is the system's on macOS", () => {
    expect(drawsTitleBar('', mac)).toBe(false)
  })
})

// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Solid } from '../lib/backend/types'
import { BAR, CARD, watchShape } from './shape'

let reports: Solid[][]
let held: boolean
let stop: () => void

beforeEach(() => {
  vi.stubGlobal('requestAnimationFrame', (run: FrameRequestCallback) => {
    run(0)
    return 0
  })
  document.body.innerHTML = '<div id="app"><div class="pinboard"><div class="bar"></div><div class="pinboard-cards"></div></div></div>'
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    const width = this.classList.contains('bar') ? 600 : 0
    return { left: 0, top: 0, width, height: width ? 56 : 0, right: width, bottom: width ? 56 : 0, x: 0, y: 0, toJSON: () => ({}) }
  })
  reports = []
  stop = watchShape(document.getElementById('app')!, BAR, (solids, holding) => {
    reports.push(solids)
    held = holding
  })
})

afterEach(() => {
  stop()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
  document.body.innerHTML = ''
})

describe('watching the shape of the bar', () => {
  it('reports the bar at once', () => {
    expect(reports).toEqual([[{ x: 0, y: 0, width: 600, height: 56 }]])
  })

  it('takes the whole window while a button is held, so a drag that leaves the bar keeps going', () => {
    window.dispatchEvent(new MouseEvent('pointerdown'))
    expect(reports.at(-1)).toEqual([{ x: 0, y: 0, width: window.innerWidth, height: window.innerHeight }])
    expect(held).toBe(true)
    window.dispatchEvent(new MouseEvent('pointerup'))
    expect(held).toBe(false)
    expect(reports.at(-1)).toEqual([{ x: 0, y: 0, width: 600, height: 56 }])
  })

  it('ends the hold on a move without a button, as a drag of the window swallows the release', () => {
    window.dispatchEvent(new MouseEvent('pointerdown'))
    window.dispatchEvent(new MouseEvent('pointermove', { buttons: 1 }))
    expect(reports.at(-1)?.[0]?.width).toBe(window.innerWidth)
    window.dispatchEvent(new MouseEvent('pointermove', { buttons: 0 }))
    expect(reports.at(-1)).toEqual([{ x: 0, y: 0, width: 600, height: 56 }])
  })

  it('reports only the card in the note card window', () => {
    stop()
    document.body.innerHTML = '<div id="app"><div class="note-room"><div class="note-card"></div></div></div>'
    vi.mocked(Element.prototype.getBoundingClientRect).mockImplementation(function (this: Element) {
      const card = this.classList.contains('note-card')
      return { left: 16, top: 16, width: card ? 464 : 496, height: card ? 280 : 312, right: 480, bottom: 296, x: 16, y: 16, toJSON: () => ({}) }
    })
    reports = []
    stop = watchShape(document.getElementById('app')!, CARD, (solids) => reports.push(solids))
    expect(reports).toEqual([[{ x: 16, y: 16, width: 464, height: 280 }]])
  })

  it('reports nothing twice', () => {
    window.dispatchEvent(new Event('resize'))
    expect(reports).toHaveLength(1)
  })
})

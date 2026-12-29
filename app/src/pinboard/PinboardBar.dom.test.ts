// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { idleSnapshot, type Backend, type Pinboard } from '../lib/backend/types'
import PinboardBar from './PinboardBar.svelte'

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver

let bar: ReturnType<typeof mount> | undefined
let startDrag: ReturnType<typeof vi.fn>
let setTool: ReturnType<typeof vi.fn>

function show(over: Partial<Pinboard> = {}): HTMLElement {
  startDrag = vi.fn(async () => {})
  setTool = vi.fn(async () => {})
  const backend = { startDrag, setTool } as unknown as Backend
  const board = { ...idleSnapshot('1.2.0').pinboard, open: true, ...over }
  bar = mount(PinboardBar, { target: document.body, props: { board, act: (call) => void call(backend), onApprove: () => {} } })
  flushSync()
  return document.querySelector<HTMLElement>('[role="toolbar"]')!
}

function drag(from: Element) {
  from.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, buttons: 1 }))
  from.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, buttons: 1 }))
  from.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }))
}

afterEach(() => {
  if (bar) unmount(bar)
  bar = undefined
  document.body.innerHTML = ''
})

describe('the pinboard bar', () => {
  it('moves its window when dragged by its grip', () => {
    const toolbar = show()
    drag(toolbar.querySelector('.bar-grip')!)
    expect(startDrag).toHaveBeenCalledTimes(1)
  })

  it('moves its window when dragged by a free spot between the buttons', () => {
    drag(show())
    expect(startDrag).toHaveBeenCalledTimes(1)
  })

  it('leaves a press on a button to the button', () => {
    drag(show().querySelector('button')!)
    expect(startDrag).not.toHaveBeenCalled()
  })

  it('hands on a click on the tool in hand, so it can be put down', () => {
    show({ tool: 'mark' }).querySelector<HTMLElement>('[aria-pressed="true"]')!.click()
    expect(setTool).toHaveBeenCalledWith('mark')
  })

  it('shows no tool as chosen once every tool is put down', () => {
    const tools = [...show({ tool: null }).querySelectorAll('.bar-tools button')]
    expect(tools.map((tool) => tool.getAttribute('aria-pressed'))).toEqual(['false', 'false', 'false', 'false'])
  })

  it('takes a click without a move for a click', () => {
    const toolbar = show()
    toolbar.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, buttons: 1 }))
    toolbar.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }))
    toolbar.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, buttons: 0 }))
    expect(startDrag).not.toHaveBeenCalled()
  })
})

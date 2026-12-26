// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Click, Target } from '../lib/backend/types'
import Finder from './Finder.svelte'

const TARGET: Target = { kind: 'window', title: 'Notes', width: 1600, height: 1000 }

let finder: ReturnType<typeof mount> | undefined

function show(clicked: Click | null, working = true) {
  const props = $state({ picture: 'data:image/png;base64,AA', target: TARGET, shared: true, working, clicked })
  finder = mount(Finder, { target: document.body, props })
  flushSync()
  return props
}

const dot = () => document.querySelector<HTMLElement>('.finder-click')

beforeEach(() => vi.useFakeTimers())

afterEach(() => {
  if (finder) unmount(finder)
  finder = undefined
  document.body.innerHTML = ''
  vi.useRealTimers()
})

describe('the finder', () => {
  it('marks where the assistant clicked, for a moment', () => {
    show({ x: 0.25, y: 0.5, n: 1 })
    expect(dot()?.style.left).toBe('25%')
    expect(dot()?.style.top).toBe('50%')
    vi.advanceTimersByTime(3000)
    flushSync()
    expect(dot()).toBeNull()
  })

  it('marks a new click on the same spot again', () => {
    const props = show({ x: 0.25, y: 0.5, n: 1 })
    vi.advanceTimersByTime(3000)
    props.clicked = { x: 0.25, y: 0.5, n: 2 }
    flushSync()
    expect(dot()).not.toBeNull()
  })

  it('keeps the mark of one click as long as it does when the snapshot is sent again', () => {
    const props = show({ x: 0.25, y: 0.5, n: 1 })
    vi.advanceTimersByTime(2000)
    props.clicked = { x: 0.25, y: 0.5, n: 1 }
    flushSync()
    vi.advanceTimersByTime(1000)
    flushSync()
    expect(dot()).toBeNull()
  })

  it('shows no mark while no work goes on', () => {
    show({ x: 0.25, y: 0.5, n: 1 }, false)
    expect(dot()).toBeNull()
  })
})

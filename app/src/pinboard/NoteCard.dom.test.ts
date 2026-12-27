// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { idleSnapshot, type Backend, type Note, type Snapshot } from '../lib/backend/types'
import NoteCard from './NoteCard.svelte'
import PinboardView from './PinboardView.svelte'

let resized: (() => void) | undefined
globalThis.ResizeObserver = class {
  constructor(changed: () => void) {
    resized = changed
  }
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver

let shown: ReturnType<typeof mount> | undefined
let setCardSize: ReturnType<typeof vi.fn>

const PIN: Note = { id: 3, text: '', author: '', spots: 1, kind: 'pin' }

function snap(editing: Note | null): Snapshot {
  const idle = idleSnapshot('1.2.0')
  return { ...idle, shared: true, pinboard: { ...idle.pinboard, open: true, editing } }
}

function show(view: typeof NoteCard | typeof PinboardView, editing: Note | null): void {
  setCardSize = vi.fn(async () => {})
  const backend = { setCardSize } as unknown as Backend
  shown = mount(view, { target: document.body, props: { snap: snap(editing), act: (call) => void call(backend) } })
  flushSync()
}

afterEach(() => {
  if (shown) unmount(shown)
  shown = undefined
  resized = undefined
  document.body.innerHTML = ''
})

describe('the note card window', () => {
  it('shows the open note', () => {
    show(NoteCard, PIN)
    expect(document.querySelector('textarea')).not.toBeNull()
  })

  it('shows nothing while no note is open', () => {
    show(NoteCard, null)
    expect(document.querySelector('textarea')).toBeNull()
  })

  it('tells the core how large the card is, so its window fits it', () => {
    show(NoteCard, PIN)
    const card = document.querySelector('.note-card')!
    card.getBoundingClientRect = () => ({ width: 463.6, height: 301.2 }) as DOMRect
    resized?.()
    expect(setCardSize).toHaveBeenLastCalledWith(464, 302)
  })

  it('leaves the bar without the open note', () => {
    show(PinboardView, PIN)
    expect(document.querySelector('textarea')).toBeNull()
  })
})

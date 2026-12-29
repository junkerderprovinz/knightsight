// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, describe, expect, it } from 'vitest'
import { idleSnapshot, type Backend, type Note, type Snapshot } from '../lib/backend/types'
import NoteCard from './NoteCard.svelte'
import PinboardView from './PinboardView.svelte'

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver

let shown: ReturnType<typeof mount> | undefined

const PIN: Note = { id: 3, text: '', author: '', spots: [{ kind: 'pin' }], kind: 'pin' }

function snap(editing: Note | null): Snapshot {
  const idle = idleSnapshot('1.2.0')
  return { ...idle, shared: true, pinboard: { ...idle.pinboard, open: true, editing } }
}

function show(view: typeof NoteCard | typeof PinboardView, editing: Note | null): void {
  const backend = {} as Backend
  shown = mount(view, { target: document.body, props: { snap: snap(editing), act: (call) => void call(backend) } })
  flushSync()
}

afterEach(() => {
  if (shown) unmount(shown)
  shown = undefined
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

  it('leaves room around the card for what it lifts out of itself', () => {
    show(NoteCard, PIN)
    expect(document.querySelector('.note-room > .note-card')).not.toBeNull()
  })

  it('leaves the bar without the open note', () => {
    show(PinboardView, PIN)
    expect(document.querySelector('textarea')).toBeNull()
  })
})

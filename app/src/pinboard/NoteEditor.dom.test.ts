// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { Backend, Note } from '../lib/backend/types'
import NoteEditor from './NoteEditor.svelte'

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver

let editor: ReturnType<typeof mount> | undefined
let backend: { undoStroke: ReturnType<typeof vi.fn>; deleteNote: ReturnType<typeof vi.fn>; saveNote: ReturnType<typeof vi.fn>; dropNote: ReturnType<typeof vi.fn> }

const DRAWING: Note = { id: 7, text: '', author: 'Sam', spots: [{ kind: 'drawing' }], kind: 'drawing', strokes: 3 }

function show(note: Note, saved = false): HTMLTextAreaElement {
  backend = { undoStroke: vi.fn(async () => {}), deleteNote: vi.fn(async () => {}), saveNote: vi.fn(async () => {}), dropNote: vi.fn(async () => {}) }
  editor = mount(NoteEditor, { target: document.body, props: { note, title: 'Checkout page', saved, act: (call) => void call(backend as unknown as Backend) } })
  flushSync()
  return document.querySelector('textarea')!
}

function press(field: HTMLElement, key: string, held: KeyboardEventInit = {}): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...held })
  field.dispatchEvent(event)
  flushSync()
  return event
}

function type(field: HTMLTextAreaElement, text: string) {
  field.value = text
  field.dispatchEvent(new Event('input', { bubbles: true }))
  flushSync()
}

afterEach(() => {
  if (editor) unmount(editor)
  editor = undefined
  document.body.innerHTML = ''
})

describe('the note editor', () => {
  it('puts the cursor in its text when it opens', () => {
    const field = show(DRAWING)
    expect(document.activeElement).toBe(field)
  })

  it('takes the last stroke back on Ctrl+Z while the note is empty', () => {
    const field = show(DRAWING)
    expect(press(field, 'z', { ctrlKey: true }).defaultPrevented).toBe(true)
    expect(backend.undoStroke).toHaveBeenCalledWith(7)
  })

  it('takes the last stroke back on Cmd+Z too', () => {
    press(show(DRAWING), 'z', { metaKey: true })
    expect(backend.undoStroke).toHaveBeenCalledWith(7)
  })

  it('leaves Ctrl+Z to the text once there is some', () => {
    const field = show(DRAWING)
    type(field, 'Here')
    expect(press(field, 'z', { ctrlKey: true }).defaultPrevented).toBe(false)
    expect(backend.undoStroke).not.toHaveBeenCalled()
  })

  it('keeps the last stroke of a drawing', () => {
    press(show({ ...DRAWING, strokes: 1 }), 'z', { ctrlKey: true })
    expect(backend.undoStroke).not.toHaveBeenCalled()
  })

  it('has no stroke to take back on a pin', () => {
    press(show({ ...DRAWING, kind: 'pin', strokes: undefined }), 'z', { ctrlKey: true })
    expect(backend.undoStroke).not.toHaveBeenCalled()
  })

  it('saves on Ctrl+Enter once there is text', () => {
    const field = show(DRAWING)
    press(field, 'Enter', { ctrlKey: true })
    expect(backend.saveNote).not.toHaveBeenCalled()
    type(field, ' Move this up ')
    press(field, 'Enter', { ctrlKey: true })
    expect(backend.saveNote).toHaveBeenCalledWith(7, 'Move this up', 'Sam')
  })

  it('deletes a saved note on the second click only', () => {
    show(DRAWING, true)
    const button = document.querySelector<HTMLElement>('.pb-foot button')!
    button.click()
    flushSync()
    expect(backend.deleteNote).not.toHaveBeenCalled()
    button.click()
    expect(backend.deleteNote).toHaveBeenCalledWith(7)
  })

  it('offers to delete only a note that was saved', () => {
    show({ ...DRAWING, kind: 'pin', strokes: undefined })
    expect(document.querySelectorAll('.pb-foot button')).toHaveLength(2)
  })

  it('closes the note on Escape', () => {
    press(show(DRAWING), 'Escape')
    expect(backend.dropNote).toHaveBeenCalled()
  })
})

// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { createFakeBackend, type FakeBackend } from '../lib/backend/fake'
import PinboardView from './PinboardView.svelte'
import { following, settled } from './testing.svelte'

let view: ReturnType<typeof mount> | undefined
let fake: FakeBackend

beforeEach(() => {
  fake = createFakeBackend({ delay: () => () => {} })
  fake.scenario('pinboard')
  view = mount(PinboardView, { target: document.body, props: following(fake) })
  flushSync()
})

afterEach(() => {
  if (view) unmount(view)
  view = undefined
  document.body.innerHTML = ''
  localStorage.clear()
})

const toasts = () => [...document.querySelectorAll('#pb-toasts > div')].map((toast) => toast.firstChild?.textContent?.trim())
const button = (within: string, text: string) => [...document.querySelectorAll<HTMLElement>(`${within} button`)].find((b) => b.textContent?.includes(text))!

async function press(target: HTMLElement): Promise<void> {
  target.click()
  await settled()
}

async function key(name: string): Promise<void> {
  document.body.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true }))
  await settled()
}

describe('the pinboard', () => {
  it('says how the tool in hand works and when it is put down', async () => {
    expect(toasts()).toEqual(['Mark: click a spot, then write your note. Shift adds more spots.'])
    await press(button('#pb-bar', 'Mark'))
    expect(toasts().at(-1)).toBe('Note mode off')
  })

  it('takes its letters and Escape while the bar has the keyboard', async () => {
    await key('s')
    expect(fake.current().pinboard.tool).toBe('pen')
    await key('Escape')
    expect(fake.current().pinboard.tool).toBeNull()
    await key('Escape')
    expect(fake.current().pinboard.tool).toBeNull()
  })

  it('asks whether the notes go along with an approval', async () => {
    await press(button('#pb-bar', 'All good'))
    expect(toasts().at(-1)).toBe('All good, nice. Should your 3 notes go along?')
    expect(fake.current().pinboard.sent).toBeNull()
    await press(button('#pb-toasts', 'Without notes'))
    expect(fake.current().pinboard.sent).toEqual({ notes: 0, approved: true })
  })

  it('says so when there is nothing to send', async () => {
    for (const { id } of fake.current().pinboard.notes) await fake.deleteNote(id)
    await settled()
    await press(button('#pb-bar', 'Send'))
    expect(fake.current().pinboard.sent).toBeNull()
    expect(toasts().at(-1)).toBe('No notes yet')
  })

  it('puts the tool down once a note is saved', async () => {
    fake.placeSpot()
    await fake.saveNote(4, 'Wider', 'Sam')
    await settled()
    expect(fake.current().pinboard.tool).toBeNull()
    expect(toasts().at(-1)).toBe('Note 4 saved')
  })

  it('deletes a note from the list on the second click', async () => {
    await press(button('#pb-bar', 'Notes'))
    const bin = document.querySelector<HTMLElement>('[aria-label="Delete note 2"]')!
    await press(bin)
    expect(fake.current().pinboard.notes).toHaveLength(3)
    await press(bin)
    expect(fake.current().pinboard.notes.map((note) => note.id)).toEqual([1, 3])
  })
})

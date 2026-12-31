// @vitest-environment jsdom
import { setGlyphResolver } from '@glimstone/svelte'
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { Backend, Desk } from '../lib/backend/types'
import { glyphForKey } from '../lib/icons'
import { t } from '../lib/locale.svelte'
import DeskAction from './DeskAction.svelte'

setGlyphResolver(glyphForKey)

let shown: ReturnType<typeof mount> | undefined
let called: string[] = []

const backend = new Proxy({} as Backend, {
  get: (_, name: string) => async (...args: unknown[]) => void called.push([name, ...args].join(' ')),
})

function show(desk: Desk, needsSetup = true): void {
  shown = mount(DeskAction, { target: document.body, props: { desk, needsSetup, act: (call) => void call(backend) } })
  flushSync()
}

const names = () => [...document.querySelectorAll('button')].map((b) => b.getAttribute('aria-label') ?? b.textContent?.trim())

const readable = () => [...document.querySelectorAll('.glim-btn-label')].map((label) => label.textContent)

function press(name: string): void {
  const button = [...document.querySelectorAll('button')].find((b) => (b.getAttribute('aria-label') ?? b.textContent?.trim()) === name)
  button!.click()
  flushSync()
}

afterEach(() => {
  if (shown) unmount(shown)
  shown = undefined
  called = []
  document.body.innerHTML = ''
  vi.unstubAllGlobals()
})

describe('the own desk buttons', () => {
  it('show an open desk and hide it again', () => {
    show({ state: 'open', shown: false })
    expect(names()).toEqual([t('desk.closeButton'), t('desk.show')])
    press(t('desk.show'))
    unmount(shown!)
    show({ state: 'open', shown: true })
    expect(names()).toEqual([t('desk.closeButton'), t('desk.hide')])
    press(t('desk.hide'))
    expect(called).toEqual(['showDesk true', 'showDesk false'])
  })

  it('give the question of a narrow window the room it needs', () => {
    vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener() {}, removeEventListener() {} }))
    show({ state: 'open', shown: false })
    expect(readable()).toEqual([t('desk.closeButton'), t('desk.show')])
    press(t('desk.closeButton'))
    expect(readable()).toEqual([t('desk.closeAsk')])
    expect(names()).toContain(t('desk.show'))
  })

  it.each(['signIn', 'opening'] as const)('offer to open again after a failed attempt (%s)', (reason) => {
    show({ state: 'failed', reason })
    expect(names()).toEqual([t('desk.remove'), t('desk.openButton')])
    press(t('desk.openButton'))
    expect(called).toEqual(['openDesk'])
  })

  it.each([{ state: 'closed' }, { state: 'missing', program: 'Xvfb' }, { state: 'failed', reason: 'opening' }] as const)('only open a desk that was never set up ($state)', (desk) => {
    show(desk, false)
    expect(names()).toEqual([t('desk.openButton')])
    press(t('desk.openButton'))
    expect(called).toEqual(['openDesk'])
  })

  it('offer the setup again after it was declined', () => {
    show({ state: 'failed', reason: 'declined' })
    expect(names()).toEqual([t('desk.retry')])
    press(t('desk.retry'))
    expect(called).toEqual(['setUpDesk'])
  })
})

// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte'
import { afterEach, describe, expect, it } from 'vitest'
import type { Backend, Desk } from '../lib/backend/types'
import { t } from '../lib/locale.svelte'
import DeskAction from './DeskAction.svelte'

let shown: ReturnType<typeof mount> | undefined
let called: string[] = []

const backend = new Proxy({} as Backend, {
  get: (_, name: string) => async (...args: unknown[]) => void called.push([name, ...args].join(' ')),
})

function show(desk: Desk): void {
  shown = mount(DeskAction, { target: document.body, props: { desk, act: (call) => void call(backend) } })
  flushSync()
}

const names = () => [...document.querySelectorAll('button')].map((b) => b.getAttribute('aria-label') ?? b.textContent?.trim())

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
})

describe('the own desk buttons', () => {
  it('offer to open again after a wrong password', () => {
    show({ state: 'failed', reason: 'signIn' })
    expect(names()).toEqual([t('desk.remove'), t('desk.openButton')])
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

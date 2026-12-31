import { describe, expect, it } from 'vitest'
import { render } from 'svelte/server'
import { createFakeBackend, SCENARIOS } from '../lib/backend/fake'
import { t } from '../lib/locale.svelte'
import Shell from '../Shell.svelte'
import PinboardView from '../pinboard/PinboardView.svelte'
import Preview from './Preview.svelte'

describe('every state renders', () => {
  for (const name of SCENARIOS) {
    it(name, () => {
      const fake = createFakeBackend({ delay: () => () => {} })
      fake.scenario(name)
      const snap = fake.current()
      const act = () => {}
      const panel = render(Shell, { props: { snap, error: snap.error, backend: fake, act, frame: true } })
      expect(panel.body).toContain('KnightSight')
      render(PinboardView, { props: { snap, act } })
      const preview = render(Preview, { props: { snap, error: snap.error, backend: fake, act } })
      expect(preview.body).not.toMatch(/>(empty|deskAbsent|placeSpot)\b/)
    })
  }
})

it('shows the open note beside the pinboard', () => {
  const fake = createFakeBackend({ delay: () => () => {} })
  fake.scenario('editing')
  const snap = fake.current()
  expect(render(Preview, { props: { snap, error: null, backend: fake, act: () => {} } }).body).toContain('<textarea')
})

it('draws the logo inline', () => {
  const fake = createFakeBackend({ delay: () => () => {} })
  const panel = render(Shell, { props: { snap: fake.current(), error: null, backend: fake, act: () => {}, frame: true } })
  expect(panel.body).toMatch(/<span class="glim-page-head-mark"[^>]*><svg/)
  expect(panel.body).not.toContain('src="<svg')
})

it('keeps the desk in the picture after a wrong password', () => {
  const fake = createFakeBackend({ delay: () => () => {} })
  fake.scenario('deskSignInFailed')
  const body = render(Shell, { props: { snap: fake.current(), error: null, backend: fake, act: () => {}, frame: true } }).body
  expect(body).toContain(t('desk.failedSignIn'))
  expect(body).not.toContain(t('desk.ask'))
})

it('offers a restart only where the shell can do one', () => {
  const fake = createFakeBackend({ delay: () => () => {} })
  fake.scenario('unreachable')
  const props = { snap: fake.current(), error: fake.current().error, backend: fake, act: () => {}, frame: true }
  expect(render(Shell, { props }).body).not.toContain('glim-notice-action')
  expect(render(Shell, { props: { ...props, onRestart: () => {} } }).body).toContain('glim-notice-action')
})

it('keeps the idle way of working beside the live one', () => {
  const fake = createFakeBackend({ delay: () => () => {} })
  fake.scenario('shared')
  const props = { snap: fake.current(), error: null, backend: fake, act: () => {}, frame: true }
  const body = render(Shell, { props }).body
  expect(body).toContain(t('mode.foreground'))
  expect(body).toContain(t('mode.background'))
  expect(body.match(/class="vf-mode[^"]*is-live/g)).toHaveLength(1)
})

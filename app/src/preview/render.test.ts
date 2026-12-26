import { describe, expect, it } from 'vitest'
import { render } from 'svelte/server'
import { createFakeBackend, SCENARIOS } from '../lib/backend/fake'
import { DIRECTIONS } from '../lib/direction'
import { t } from '../lib/locale.svelte'
import Shell from '../Shell.svelte'
import PinboardView from '../pinboard/PinboardView.svelte'
import Preview from './Preview.svelte'

describe('every state renders in every direction', () => {
  for (const name of SCENARIOS) {
    it(name, () => {
      const fake = createFakeBackend({ delay: () => () => {} })
      fake.scenario(name)
      const snap = fake.current()
      const act = () => {}
      for (const direction of DIRECTIONS) {
        const panel = render(Shell, { props: { snap, error: snap.error, backend: fake, act, frame: true, direction } })
        expect(panel.body).toContain('KnightSight')
      }
      render(PinboardView, { props: { snap, act } })
      const preview = render(Preview, { props: { snap, error: snap.error, backend: fake, act } })
      expect(preview.body).not.toMatch(/>(empty|deskAbsent|placeSpot)\b/)
    })
  }
})

it('draws the logo inline', () => {
  const fake = createFakeBackend({ delay: () => () => {} })
  const panel = render(Shell, { props: { snap: fake.current(), error: null, backend: fake, act: () => {}, frame: true } })
  expect(panel.body).toMatch(/<span class="glim-page-head-mark"[^>]*><svg/)
  expect(panel.body).not.toContain('src="<svg')
})

it('offers a restart only where the shell can do one', () => {
  const fake = createFakeBackend({ delay: () => () => {} })
  fake.scenario('unreachable')
  const props = { snap: fake.current(), error: fake.current().error, backend: fake, act: () => {}, frame: true }
  expect(render(Shell, { props }).body).not.toContain('glim-notice-action')
  expect(render(Shell, { props: { ...props, onRestart: () => {} } }).body).toContain('glim-notice-action')
})

it('keeps the idle way of working in A beside the live one', () => {
  const fake = createFakeBackend({ delay: () => () => {} })
  fake.scenario('shared')
  const props = { snap: fake.current(), error: null, backend: fake, act: () => {}, frame: true, direction: 'a' as const }
  const body = render(Shell, { props }).body
  expect(body).toContain(t('mode.foreground'))
  expect(body).toContain(t('mode.background'))
  expect(body.match(/class="vf-mode[^"]*is-live/g)).toHaveLength(1)
})

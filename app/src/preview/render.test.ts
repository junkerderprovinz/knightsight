import { describe, expect, it } from 'vitest'
import { render } from 'svelte/server'
import { createFakeBackend, SCENARIOS } from '../lib/backend/fake'
import Shell from '../Shell.svelte'
import PinboardView from '../pinboard/PinboardView.svelte'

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
    })
  }
})

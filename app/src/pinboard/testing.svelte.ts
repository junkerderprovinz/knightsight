import { flushSync } from 'svelte'
import type { FakeBackend } from '../lib/backend/fake'
import type { Backend, Snapshot } from '../lib/backend/types'

/** The props of a page that follows the fake, as App.svelte hands them on. */
export function following(fake: FakeBackend): { snap: Snapshot; act: (call: (b: Backend) => Promise<unknown>) => void } {
  let snap = $state.raw(fake.current())
  fake.watch((next) => (snap = next))
  return {
    get snap() {
      return snap
    },
    act: (call) => void call(fake),
  }
}

/** Lets the fake answer and the page draw what changed. */
export async function settled(): Promise<void> {
  await Promise.resolve()
  flushSync()
}

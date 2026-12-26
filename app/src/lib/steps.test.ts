import { describe, expect, it } from 'vitest'
import { createFakeBackend } from './backend/fake'
import { idleSnapshot, type Action, type Snapshot } from './backend/types'
import { nextSteps, type Step } from './steps'

const shared = (working: Action | null): Snapshot => ({ ...idleSnapshot('2.0.0'), shared: true, working })

function play(actions: (Action | null)[]): Step[] {
  let steps: Step[] = []
  let before: Snapshot | null = null
  for (const action of actions) {
    const next = shared(action)
    steps = nextSteps(steps, before, next)
    before = next
  }
  return steps
}

describe('nextSteps', () => {
  it('keeps the last three actions, newest first', () => {
    const steps = play([{ kind: 'look' }, { kind: 'click' }, { kind: 'type' }, { kind: 'key', keys: ['ctrl', 's'] }])
    expect(steps.map((s) => s.action.kind)).toEqual(['key', 'type', 'click'])
  })

  it('counts an action reported twice in a row once', () => {
    expect(play([{ kind: 'type' }, { kind: 'type' }])).toHaveLength(1)
  })

  it('counts the same action again after a pause', () => {
    expect(play([{ kind: 'click' }, null, { kind: 'click' }])).toHaveLength(2)
  })

  it('tells two different chords apart', () => {
    expect(play([{ kind: 'key', keys: ['ctrl', 's'] }, { kind: 'key', keys: ['ctrl', 'z'] }])).toHaveLength(2)
  })

  it('forgets everything once the share ends', () => {
    const steps = play([{ kind: 'click' }])
    expect(nextSteps(steps, shared(null), idleSnapshot('2.0.0'))).toEqual([])
  })

  it('gets a short history from the fake while it works', () => {
    const fake = createFakeBackend({ delay: () => () => {} })
    let steps: Step[] = []
    let before: Snapshot | null = null
    fake.watch((next) => {
      steps = nextSteps(steps, before, next)
      before = next
    })
    fake.scenario('working')
    expect(steps.map((s) => s.action.kind)).toEqual(['type', 'key', 'click'])
  })
})

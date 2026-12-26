import type { Action, Snapshot } from './backend/types'

export interface Step {
  id: number
  action: Action
}

export const STEPS_KEPT = 3

const sameAction = (a: Action | null | undefined, b: Action) => !!a && JSON.stringify(a) === JSON.stringify(b)

/**
 * The assistant's last actions in the share, newest first. It has to see every
 * snapshot, since the backend only ever reports the action going on now, and a
 * snapshot that repeats that action is the same step reported again.
 */
export function nextSteps(steps: Step[], before: Snapshot | null, next: Snapshot): Step[] {
  if (!next.shared) return steps.length ? [] : steps
  if (!next.working || sameAction(before?.working, next.working)) return steps
  const id = (steps[0]?.id ?? 0) + 1
  return [{ id, action: next.working }, ...steps].slice(0, STEPS_KEPT)
}

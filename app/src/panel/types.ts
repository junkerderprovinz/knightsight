import type { Backend, ErrorCode, Snapshot } from '../lib/backend/types'
import type { Step } from '../lib/steps'

export type Act = (call: (b: Backend) => Promise<unknown>) => void

/** What every layout of the main page gets: the same state and the same ways to act on it. */
export interface DirectionProps {
  snap: Snapshot
  error: ErrorCode | null
  act: Act
  steps: Step[]
  /** Restarts the core while it does not answer, where the shell can. */
  onRestart?: () => void
}

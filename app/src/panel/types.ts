import type { Backend, ErrorCode, Snapshot } from '../lib/backend/types'

export type Act = (call: (b: Backend) => Promise<unknown>) => void

/** The main page's view of the core: its state and the ways to act on it. */
export interface MainPageProps {
  snap: Snapshot
  error: ErrorCode | null
  act: Act
  /** Restarts the core while it does not answer, where the shell can. */
  onRestart?: () => void
}

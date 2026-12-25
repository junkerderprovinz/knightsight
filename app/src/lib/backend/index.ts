import type { Backend } from './types'

export type { Backend } from './types'

/** Inside the Tauri shell the Rust core answers, anywhere else the fake does. */
export function insideTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export async function connect(version: string): Promise<Backend> {
  if (import.meta.env.MODE !== 'web' && insideTauri()) {
    const { connectTauri } = await import('./tauri')
    return connectTauri()
  }
  const { createFakeBackend } = await import('./fake')
  return createFakeBackend({ version })
}

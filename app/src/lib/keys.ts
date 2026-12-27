export interface Shortcuts {
  pinboard: readonly string[]
  stop: readonly string[]
}

/** The global shortcuts the core registers, on a Mac with the keys 1.x had there. */
export function shortcuts(mac: boolean): Shortcuts {
  return mac
    ? { pinboard: ['cmd', 'shift', 'a'], stop: ['ctrl', 'option', 'shift', 'x'] }
    : { pinboard: ['ctrl', 'shift', 'a'], stop: ['ctrl', 'alt', 'shift', 'x'] }
}

export const ON_MAC = globalThis.navigator?.userAgent.includes('Mac') ?? false

const here = shortcuts(ON_MAC)
export const PINBOARD_KEYS = here.pinboard
export const STOP_KEYS = here.stop

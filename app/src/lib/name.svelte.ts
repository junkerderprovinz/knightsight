const KEY = 'knightsight-name'

function stored(): string | null {
  try {
    return localStorage.getItem(KEY)
  } catch {
    return null
  }
}

/** The name that goes on new notes, kept on this device. */
export const savedName = $state({ value: stored() ?? '' })

// The panel, the bar and the note's card are pages of their own that share one storage.
globalThis.addEventListener?.('storage', (event) => {
  if (event.key === KEY) savedName.value = event.newValue ?? ''
})

export function setName(name: string): void {
  savedName.value = name
  try {
    localStorage.setItem(KEY, name)
  } catch {
    // Without storage the name holds until the window closes.
  }
}

/** Takes the name 1.x put on new notes while none is kept here yet. */
export async function carryOverName(legacy: () => Promise<string>): Promise<void> {
  if (stored() !== null) return
  const name = (await legacy()).trim()
  if (name && stored() === null) setName(name)
}

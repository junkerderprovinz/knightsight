const KEY = 'knightsight-name'

function read(): string {
  try {
    return localStorage.getItem(KEY) ?? ''
  } catch {
    return ''
  }
}

/** The name that goes on new notes, kept on this device. */
export const savedName = $state({ value: read() })

export function setName(name: string): void {
  savedName.value = name
  try {
    localStorage.setItem(KEY, name)
  } catch {
    // Without storage the name holds until the window closes.
  }
}

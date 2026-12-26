// The three layouts of the main page. The browser preview switches them, and a
// link opens one with ?richtung=b.

export const DIRECTIONS = ['a', 'b', 'c'] as const
export type Direction = (typeof DIRECTIONS)[number]

export const DEFAULT_DIRECTION: Direction = 'a'
const PARAM = 'richtung'

function known(value: string | null | undefined): Direction | null {
  const lower = value?.trim().toLowerCase()
  return DIRECTIONS.find((d) => d === lower) ?? null
}

/** Reads the query first, then the hash, so both ?richtung=b and #richtung=b work. */
export function directionFrom(search: string, hash = ''): Direction {
  return known(new URLSearchParams(search).get(PARAM)) ?? known(new URLSearchParams(hash.replace(/^#/, '')).get(PARAM)) ?? DEFAULT_DIRECTION
}

/** The query with the direction set, keeping every other parameter. */
export function withDirection(search: string, direction: Direction): string {
  const params = new URLSearchParams(search)
  params.set(PARAM, direction)
  return `?${params}`
}

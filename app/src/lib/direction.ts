// The three layouts of the main page. The browser preview switches them through
// the hash, so a link or a pinboard dot opens one with #richtung=b.

export const DIRECTIONS = ['a', 'b', 'c'] as const
export type Direction = (typeof DIRECTIONS)[number]

export const DEFAULT_DIRECTION: Direction = 'a'
const PARAM = 'richtung'

export function directionFrom(hash: string): Direction {
  const value = new URLSearchParams(hash.replace(/^#/, '')).get(PARAM)?.trim().toLowerCase()
  return DIRECTIONS.find((d) => d === value) ?? DEFAULT_DIRECTION
}

export function hashFor(direction: Direction): string {
  return `#${PARAM}=${direction}`
}

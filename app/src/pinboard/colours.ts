// The bar's colours, each under the name the core keeps for it.
export const COLOURS = [
  { kept: 'blue', name: 'blue' },
  { kept: 'orange', name: 'orange' },
  { kept: 'sunflower', name: 'yellow' },
  { kept: 'green', name: 'green' },
  { kept: 'magenta', name: 'pink' },
  { kept: 'purple', name: 'violet' },
  { kept: '', name: 'grey' },
] as const

export type ColourName = (typeof COLOURS)[number]['name']

/** Blue stands in for a colour the bar does not offer. */
export function colourName(kept: string): ColourName {
  return COLOURS.find((c) => c.kept === kept)?.name ?? 'blue'
}

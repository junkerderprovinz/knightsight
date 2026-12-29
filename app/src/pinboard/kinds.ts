import type { SpotKind, Tool } from '../lib/backend/types'
import { GLYPHS } from './glyphs'

/** What sets the notes of each kind apart: the glyph on their badge and the class that colours it. */
export const KINDS = {
  mark: { glyph: GLYPHS.note, look: '' },
  pin: { glyph: GLYPHS.pin, look: 'free' },
  area: { glyph: GLYPHS.area, look: 'zone' },
  drawing: { glyph: GLYPHS.pencil, look: 'ink' },
} as const satisfies Record<SpotKind, { glyph: string; look: string }>

export const TOOLS = [
  { id: 'mark', glyph: GLYPHS.note, key: 'N' },
  { id: 'pin', glyph: GLYPHS.pin, key: 'P' },
  { id: 'area', glyph: GLYPHS.area, key: 'B' },
  { id: 'pen', glyph: GLYPHS.pencil, key: 'S' },
] as const satisfies readonly { id: Tool; glyph: string; key: string }[]

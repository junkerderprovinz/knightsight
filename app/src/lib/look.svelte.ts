import {
  DEFAULT_LAYOUT,
  DEFAULT_LIGHT,
  DEFAULT_MOTION,
  DEFAULT_SHAPE,
  DEFAULT_TONE_STRENGTH,
  LAYOUTS,
  LIGHT_STORED,
  MOTION_STORED,
  RAINBOW,
  SHAPES_STORED,
  SYSTEM_ACCENT,
  TONE_STRENGTHS,
  applyMotion,
  applyRainbow,
  cacheAppearance,
  rainbowState,
  type Layout,
  type Light,
  type Motion,
  type Shape,
  type ToneStrength,
} from '@glimstone/core/appearance'
import { DEFAULT_GLYPHS, GLYPH_STYLES, type GlyphStyle } from '@glimstone/core/glyphStyle'
import { applyDisco } from '@glimstone/core/disco'
import { getLabelMode, type LabelMode } from '@glimstone/core/controls'

// What the Look page sets. GlimStone keeps shape, colours, light, glyphs and
// layout in its own cache; theme, motion and disco are the app's to keep.

export type Theme = 'dark' | 'light' | 'system'

const THEMES: Theme[] = ['dark', 'light', 'system']
const THEME_KEY = 'knightsight-theme'
const MOTION_KEY = 'knightsight-motion'
const DISCO_KEY = 'knightsight-disco'
const HEX = /^#[0-9a-fA-F]{6}$/

function read(key: string): string | null {
  try {
    return localStorage.getItem(key)
  } catch {
    return null
  }
}

function write(key: string, value: string): void {
  try {
    localStorage.setItem(key, value)
  } catch {
    // Without storage the choice holds until the window closes.
  }
}

interface Cached {
  shape?: string
  accent?: string
  light?: string
  glyphs?: string
  layout?: string
  tone?: string
  toneStrength?: string
}

function cached(): Cached {
  try {
    return JSON.parse(read('glim-appearance') ?? '{}') as Cached
  } catch {
    return {}
  }
}

const c = cached()
const storedTheme = read(THEME_KEY)
const storedMotion = read(MOTION_KEY)

export const look = $state({
  theme: (THEMES.includes(storedTheme as Theme) ? storedTheme : 'system') as Theme,
  motion: (MOTION_STORED.includes(storedMotion as Motion) ? storedMotion : DEFAULT_MOTION) as Motion,
  shape: (SHAPES_STORED.includes(c.shape as Shape) ? c.shape : DEFAULT_SHAPE) as Shape,
  // '' is GlimStone's default accent.
  accent: c.accent && (HEX.test(c.accent) || c.accent === SYSTEM_ACCENT) ? c.accent : '',
  light: (LIGHT_STORED.includes(c.light as Light) ? c.light : DEFAULT_LIGHT) as Light,
  glyphs: (GLYPH_STYLES.includes(c.glyphs as GlyphStyle) ? c.glyphs : DEFAULT_GLYPHS) as GlyphStyle,
  layout: (LAYOUTS.includes(c.layout as Layout) ? c.layout : DEFAULT_LAYOUT) as Layout,
  labels: getLabelMode('buttons') as LabelMode,
  // '' lets the stone follow the accent.
  tone: c.tone && HEX.test(c.tone) ? c.tone : '',
  toneStrength: (TONE_STRENGTHS.includes(c.toneStrength as ToneStrength) ? c.toneStrength : DEFAULT_TONE_STRENGTH) as ToneStrength,
  disco: read(DISCO_KEY) === 'on',
})

/** tokens.css follows the system without the attribute. */
export function applyTheme(theme: Theme): void {
  if (theme === 'system') document.documentElement.removeAttribute('data-theme')
  else document.documentElement.setAttribute('data-theme', theme)
}

export function applyStoredLook(): void {
  applyTheme(look.theme)
  applyMotion(look.motion)
  applyDisco(look.disco)
}

/** With the colours rotating, every start of the panel begins one colour further on. */
export function rotateColours(): void {
  const now = rainbowState()
  if (!now.on || !now.rotate) return
  applyRainbow({ ...now, seed: (now.seed + 1) % RAINBOW.length })
  persist()
}

export function persist(): void {
  cacheAppearance(look.shape, look.accent, rainbowState(), undefined, look.light, look.glyphs, look.layout, look.tone, look.toneStrength)
  write(THEME_KEY, look.theme)
  write(MOTION_KEY, look.motion)
  write(DISCO_KEY, look.disco ? 'on' : 'off')
}

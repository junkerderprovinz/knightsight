import { createRawSnippet, type Snippet } from 'svelte'
import * as G from './glyphs'
import type { Glyph } from './glyphs'
import type { Action } from './backend/types'

function glyphSvg(glyph: Glyph): string {
  return `<svg viewBox="${glyph.viewBox}" fill="currentColor" aria-hidden="true">${glyph.body}</svg>`
}

export function glyph(g: Glyph): Snippet {
  return createRawSnippet(() => ({ render: () => glyphSvg(g) }))
}

export function rawSnippet(markup: string): Snippet {
  return createRawSnippet(() => ({ render: () => markup }))
}

// The mark each label key wears.
const BY_KEY: Record<string, Glyph> = {
  'common.close': G.IconClose,
  'common.cancel': G.IconClose,
  'common.copy': G.IconCopy,
  'nav.settings': G.IconGear,
  'nav.back': G.IconBack,
  settings: G.IconGear,
  info: G.IconInfo,
  'pick.window': G.IconBrowser,
  'pick.region': G.IconRegion,
  'pick.screen': G.IconDesktop,
  'pick.cancel': G.IconClose,
  'share.start': G.IconPlay,
  'share.stop': G.IconStop,
  'pinboard.title': G.IconNote,
  'pinboard.mark': G.IconMark,
  'pinboard.pin': G.IconPin,
  'pinboard.area': G.IconRegion,
  'pinboard.pen': G.IconPencil,
  'pinboard.notes': G.IconViewList,
  'pinboard.send': G.IconSendTest,
  'pinboard.allGood': G.IconConfirm,
  'pinboard.close': G.IconClose,
  'note.save': G.IconSave,
  'note.delete': G.IconTrash,
  'note.strokeBack': G.IconUndo,
  'note.goThere': G.IconForward,
  'list.saveFile': G.IconExport,
  'list.close': G.IconClose,
  'approve.along': G.IconSendTest,
  'approve.only': G.IconConfirm,
  'desk.setUp': G.IconInstall,
  'desk.openButton': G.IconPower,
  'desk.closeButton': G.IconClose,
  'desk.remove': G.IconTrash,
  'desk.retry': G.IconRetry,
  'share.change': G.IconPencil,
  'error.restart': G.IconRetry,
  'general.noticesBack': G.IconEye,
  'settings.general': G.IconTabGeneral,
  'settings.look': G.IconTabLook,
  'settings.info': G.IconInfo,
}

const snippets = new Map<string, Snippet>()

export function glyphForKey(key: string): Snippet | undefined {
  const g = BY_KEY[key]
  if (!g) return undefined
  let snippet = snippets.get(key)
  if (!snippet) {
    snippet = glyph(g)
    snippets.set(key, snippet)
  }
  return snippet
}

const ACTION_GLYPHS: Record<Action['kind'], Glyph> = {
  look: G.IconEye,
  click: G.IconPointer,
  rightClick: G.IconPointer,
  doubleClick: G.IconPointer,
  scroll: G.IconMoveDown,
  type: G.IconKeyboard,
  key: G.IconKeyboard,
}

const actionSnippets = new Map<Action['kind'], Snippet>()

export function actionGlyph(kind: Action['kind']): Snippet {
  let snippet = actionSnippets.get(kind)
  if (!snippet) {
    snippet = glyph(ACTION_GLYPHS[kind])
    actionSnippets.set(kind, snippet)
  }
  return snippet
}

// Brand marks go only where the brand is meant, never through a label key.
export const githubGlyph = glyph(G.IconGithub)
export const discordGlyph = glyph(G.IconDiscord)
export const paypalGlyph = glyph(G.IconPayPal)
export const bitcoinGlyph = glyph(G.IconBitcoin)

export const THEME_GLYPHS = { dark: G.IconMoon, light: G.IconSun, system: G.IconThemeSystem }
export const SHAPE_GLYPHS = { round: G.IconCornerRound, soft: G.IconCornerSoft, square: G.IconCornerSquare }
export const MOTION_GLYPHS = { off: G.IconMotionOff, subtle: G.IconMotionSubtle, wild: G.IconMotionWild }
export const LABEL_GLYPHS = { text: G.IconLabelText, textGlyph: G.IconLabelTextGlyph, glyph: G.IconLabelGlyph, reactive: G.IconLabelReactive }
export const LAYOUT_GLYPHS = { cards: G.IconLayoutCards, flat: G.IconLayoutFlat }
export const GLYPH_STYLE_GLYPHS = { filled: G.IconGlyphsFilled, line: G.IconGlyphsLine }
export const LIGHT_GLYPHS = { off: G.IconLightOff, edge: G.IconLightEdge, glow: G.IconLightGlow }

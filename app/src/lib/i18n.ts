import { ON_MAC } from './keys'
import { de, en, type Key, type Locale, type PluralKey } from './strings'

export const LANGS = [
  'en', 'de', 'fr', 'es', 'it', 'pt', 'nl', 'pl', 'ru', 'uk', 'cs', 'sv', 'da', 'fi', 'no', 'tr', 'el', 'hu', 'ro', 'ja', 'ko',
  'zh', 'ar', 'he', 'th', 'vi', 'bg', 'sk', 'sl', 'hr', 'sr', 'lt', 'lv', 'et', 'is', 'ca', 'gl', 'eu', 'id', 'ms', 'hi', 'fa',
] as const
export type Lang = (typeof LANGS)[number]
export type Params = Record<string, string | number>

const RIGHT_TO_LEFT: readonly Lang[] = ['ar', 'he', 'fa']

// Tags for a language that goes by another code here.
const SAME: Record<string, Lang> = { nb: 'no', nn: 'no', iw: 'he', in: 'id' }

// Each is a chunk of its own, so the window only reads the one it shows.
const files = import.meta.glob<{ default: Locale }>('./locales/*.ts')
const tables: Partial<Record<Lang, Partial<Record<string, string>>>> = { en, de }

/** Fetches the words of a language, which until then reads as English. */
export async function loadLang(lang: Lang): Promise<void> {
  const file = files[`./locales/${lang}.ts`]
  if (tables[lang] || !file) return
  tables[lang] = (await file()).default
}

/** The first of these languages the panel speaks, English when it speaks none. */
export function langOf(tags: readonly string[]): Lang {
  for (const tag of tags) {
    const code = tag.trim().toLowerCase().split(/[-_]/)[0] ?? ''
    const lang = SAME[code] ?? LANGS.find((known) => known === code)
    if (lang) return lang
  }
  return 'en'
}

export function direction(lang: Lang): 'ltr' | 'rtl' {
  return RIGHT_TO_LEFT.includes(lang) ? 'rtl' : 'ltr'
}

export function translate(lang: Lang, key: Key, params?: Params): string {
  return fill(tables[lang]?.[key] ?? en[key], params)
}

function fill(text: string, params?: Params): string {
  if (!params) return text
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => (name in params ? String(params[name]) : whole))
}

// The plural rules know Norwegian by its written form, and Portuguese alone as Brazil counts.
const COUNTS_AS: Partial<Record<Lang, string>> = { no: 'nb', pt: 'pt-PT' }

/** Which of a language's plural forms goes with this count. */
export function pluralForm(lang: Lang, count: number): Intl.LDMLPluralRule {
  return new Intl.PluralRules(COUNTS_AS[lang] ?? lang).select(count)
}

export function plural(lang: Lang, base: PluralKey, count: number, params?: Params): string {
  const text = tables[lang]?.[`${base}.${pluralForm(lang, count)}`]
  const all = { count, ...params }
  return text === undefined ? translate(lang, `${base}.other`, all) : fill(text, all)
}

const KEYS: Record<string, Key> = {
  ctrl: 'key.ctrl',
  control: 'key.ctrl',
  strg: 'key.ctrl',
  shift: 'key.shift',
  enter: 'key.enter',
  space: 'key.space',
  pageup: 'key.pageup',
  pagedown: 'key.pagedown',
  backspace: 'key.backspace',
  delete: 'key.delete',
  del: 'key.delete',
}

// On a Mac the modifiers keep the names printed on its keys in every language.
const MAC_KEYS: Record<string, string> = { ctrl: 'Ctrl', control: 'Ctrl', strg: 'Ctrl', cmd: 'Cmd', command: 'Cmd', meta: 'Cmd' }

function keyName(lang: Lang, key: string, mac: boolean): string {
  const name = key.toLowerCase()
  if (mac && MAC_KEYS[name]) return MAC_KEYS[name]
  if (name === 'option' || (mac && (name === 'alt' || name === 'opt'))) return lang === 'de' ? 'Alt' : 'Option'
  if (name === 'escape') return 'Esc'
  const known = KEYS[name]
  if (known) return translate(lang, known)
  return key.charAt(0).toUpperCase() + key.slice(1)
}

/** A chord such as ["ctrl", "s"] in the language's own key names: Strg+S. */
export function keyChord(lang: Lang, keys: readonly string[], mac = ON_MAC): string {
  return keys.map((key) => keyName(lang, key, mac)).join('+')
}

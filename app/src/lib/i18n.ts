import { ON_MAC } from './keys'
import { de, en, keyNames, macKeyNames, type Key, type Strings } from './strings'

export type Lang = 'en' | 'de'
export type Params = Record<string, string | number>

export const LANGS: readonly Lang[] = ['en', 'de']
const TABLES: Record<Lang, Strings> = { en, de }

/** German for a German browser or system, English for every other language. */
export function langOf(tags: readonly string[]): Lang {
  const first = tags.find((tag) => tag.trim() !== '')
  return first?.toLowerCase().startsWith('de') ? 'de' : 'en'
}

export function translate(lang: Lang, key: Key, params?: Params): string {
  const text: string = TABLES[lang][key]
  if (!params) return text
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => (name in params ? String(params[name]) : whole))
}

type PluralBase<K> = K extends `${infer B}.one` ? B : never
export type PluralKey = PluralBase<Key>

export function plural(lang: Lang, base: PluralKey, count: number, params?: Params): string {
  const key = `${base}.${count === 1 ? 'one' : 'other'}` as Key
  return translate(lang, key, { count, ...params })
}

/** A chord such as ["ctrl", "s"] in the language's own key names: Strg+S. */
export function keyChord(lang: Lang, keys: readonly string[], mac = ON_MAC): string {
  const names = mac ? { ...keyNames[lang], ...macKeyNames[lang] } : keyNames[lang]
  return keys
    .map((key) => {
      const known = names[key.toLowerCase()]
      if (known) return known
      return key.length === 1 ? key.toUpperCase() : key.charAt(0).toUpperCase() + key.slice(1)
    })
    .join('+')
}

import { componentText } from '@glimstone/core'
import { LANGS, langOf, plural, translate, type Lang, type Params, type PluralKey } from './i18n'
import type { Key } from './strings'

const STORED = 'knightsight-lang'

function stored(): Lang | null {
  try {
    const value = localStorage.getItem(STORED)
    return LANGS.includes(value as Lang) ? (value as Lang) : null
  } catch {
    return null
  }
}

const current = $state({ lang: stored() ?? langOf(typeof navigator === 'undefined' ? [] : navigator.languages) })

export function lang(): Lang {
  return current.lang
}

export function setLang(next: Lang): void {
  current.lang = next
  document.documentElement.lang = next
  try {
    localStorage.setItem(STORED, next)
  } catch {
    // Without storage the choice lasts until the window closes.
  }
}

export function t(key: Key, params?: Params): string {
  return translate(current.lang, key, params)
}

export function tn(base: PluralKey, count: number, params?: Params): string {
  return plural(current.lang, base, count, params)
}

/** GlimStone's own words for its components, in the panel's language. */
export function words() {
  return componentText(current.lang)
}

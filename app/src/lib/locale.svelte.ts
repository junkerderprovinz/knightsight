import { componentText } from '@glimstone/core'
import { LANGS, direction, langOf, loadLang, plural, translate, type Lang, type Params } from './i18n'
import type { Key, PluralKey } from './strings'

const STORED = 'knightsight-lang'

function known(value: string | null): Lang | null {
  return LANGS.find((lang) => lang === value) ?? null
}

/** The language the person picked, if they ever did. */
export function pickedLang(): Lang | null {
  try {
    return known(localStorage.getItem(STORED))
  } catch {
    return null
  }
}

const current = $state<{ lang: Lang }>({ lang: 'en' })

async function show(lang: Lang): Promise<void> {
  await loadLang(lang)
  current.lang = lang
  document.documentElement.lang = lang
  document.documentElement.dir = direction(lang)
}

/** Loads the picked or the system's language, before the first paint. */
export function startLang(): Promise<void> {
  // The panel, the bar and the note's card are pages of their own that share one storage.
  addEventListener('storage', (event) => {
    const next = event.key === STORED && known(event.newValue)
    if (next) void show(next)
  })
  return show(pickedLang() ?? langOf(navigator.languages))
}

export function lang(): Lang {
  return current.lang
}

export function setLang(next: Lang): Promise<void> {
  try {
    localStorage.setItem(STORED, next)
  } catch {
    // Without storage the choice lasts until the window closes.
  }
  return show(next)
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

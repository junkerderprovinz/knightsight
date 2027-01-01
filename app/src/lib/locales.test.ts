import { readFileSync, readdirSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { LANGUAGES } from '@glimstone/core'
import { LANGS, loadLang, plural, pluralForm, translate, type Lang } from './i18n'
import { en, type Key, type Locale, type PluralKey } from './strings'

const files = import.meta.glob<{ default: Locale }>('./locales/*.ts', { eager: true })
const CORE = '../crates/app-core/locales'
const core = (lang: string): Record<string, string> => JSON.parse(readFileSync(`${CORE}/${lang}.json`, 'utf8'))

const TRANSLATED = LANGS.filter((lang) => lang !== 'en' && lang !== 'de')
const CYRILLIC: readonly string[] = ['ru', 'uk', 'bg', 'sr']
const KEYS = Object.keys(en).filter((key) => !key.startsWith('preview.'))
const BASES = KEYS.filter((key) => key.endsWith('.one')).map((key) => key.replace(/\.one$/, '')) as PluralKey[]

const COUNTS = [...Array(201).keys(), 1_000, 1_000_000]
const forms = (lang: Lang) => [...new Set(COUNTS.map((count) => pluralForm(lang, count)))]
const placeholders = (text: string) => [...new Set([...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]))].sort()

function dashed(lang: string, text: string): boolean {
  return !CYRILLIC.includes(lang) && (/[\u2013\u2014]/.test(text) || /\s-\s/.test(text))
}

it('offers every language GlimStone does, in its order', () => {
  expect([...LANGS]).toEqual(LANGUAGES.map((option) => option.value))
})

it('has a file for every language and none besides', () => {
  expect(Object.keys(files).sort()).toEqual(TRANSLATED.map((lang) => `./locales/${lang}.ts`).sort())
  expect(readdirSync(CORE).sort()).toEqual(LANGS.map((lang) => `${lang}.json`).sort())
})

describe.each(TRANSLATED)('%s', (lang) => {
  const table = () => files[`./locales/${lang}.ts`]!.default as Record<string, string>

  it('says everything English does', () => {
    const plurals = BASES.flatMap((base) => forms(lang).map((form) => `${base}.${form}`))
    const wanted = new Set([...KEYS, ...plurals])
    expect(Object.keys(table()).sort()).toEqual([...wanted].sort())
    for (const [key, text] of Object.entries(table())) expect(text.trim(), key).not.toBe('')
  })

  it('fills the same placeholders', () => {
    for (const [key, text] of Object.entries(table())) {
      const base = key.replace(/\.(zero|one|two|few|many|other)$/, '')
      const counted = (BASES as string[]).includes(base)
      const wanted = placeholders(en[(counted ? `${base}.other` : key) as Key])
      const found = placeholders(text)
      // "One note" may spell its number out, but only where the form means a single count.
      const spelled = counted && !found.includes('count') && COUNTS.filter((count) => `${base}.${pluralForm(lang, count)}` === key).length <= 1
      expect(spelled ? [...found, 'count'].sort() : found, key).toEqual(wanted)
    }
  })

  it('counts in its own plural forms', async () => {
    await loadLang(lang)
    for (const base of BASES) {
      for (const form of forms(lang)) {
        const count = COUNTS.find((n) => pluralForm(lang, n) === form)!
        expect(plural(lang, base, count), `${base} ${count}`).toBe(table()[`${base}.${form}`]!.replaceAll('{count}', String(count)))
      }
    }
  })

  it('is shown once it is loaded', async () => {
    await loadLang(lang)
    expect(translate(lang, 'nav.settings' as Key)).toBe(table()['nav.settings'])
  })

  it('uses no dashes as punctuation', () => {
    for (const [key, text] of [...Object.entries(table()), ...Object.entries(core(lang))]) expect(dashed(lang, text), `${key}: ${text}`).toBe(false)
  })
})

describe.each(LANGS)('the core in %s', (lang) => {
  it('says everything the English core does', () => {
    const english = core('en')
    const table = core(lang)
    expect(Object.keys(table)).toEqual(Object.keys(english))
    for (const [key, text] of Object.entries(table)) {
      expect(placeholders(text), key).toEqual(placeholders(english[key]!))
      expect(text.trim(), key).not.toBe('')
    }
  })

  it('uses the words of the page where both say the same', async () => {
    await loadLang(lang)
    const table = core(lang)
    for (const key of Object.keys(table).filter((key) => KEYS.includes(key))) expect(table[key], key).toBe(translate(lang, key as Key))
  })
})

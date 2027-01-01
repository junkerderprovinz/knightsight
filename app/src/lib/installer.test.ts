import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test } from 'vitest'
import { LANGS } from './i18n'

const shell = join(import.meta.dirname, '../../src-tauri')
const { languages, customLanguageFiles } = JSON.parse(readFileSync(join(shell, 'tauri.windows.conf.json'), 'utf8')).bundle.windows.nsis as {
  languages: string[]
  customLanguageFiles: Record<string, string>
}

const lines = (language: string) =>
  [...readFileSync(join(shell, customLanguageFiles[language]!), 'utf8').matchAll(/^LangString (\w+) \$\{LANG_(\w+)\} "([^"]*)"$/gm)].map(([, name, lang, text = '']) => ({
    name,
    lang,
    marks: (text.match(/\$\{?\w+\}?|\$\\n/g) ?? []).sort().join(' '),
  }))

test('the installer speaks every language the app does', () => {
  expect(new Set(languages).size).toBe(LANGS.length)
  expect(languages[0]).toBe('English')
})

test.each(Object.keys(customLanguageFiles))('the %s installer has every message with its placeholders', (language) => {
  const own = lines(language)
  expect(own).toHaveLength(28)
  expect(own.every(({ lang }) => lang === language.toUpperCase())).toBe(true)
  expect(own.map(({ name, marks }) => `${name} ${marks}`)).toEqual(lines('Czech').map(({ name, marks }) => `${name} ${marks}`))
})

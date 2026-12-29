import { describe, expect, it } from 'vitest'
import { keyChord, langOf, plural, translate } from './i18n'

describe('langOf', () => {
  it('picks German for any German tag', () => {
    expect(langOf(['de-AT', 'en'])).toBe('de')
    expect(langOf(['DE'])).toBe('de')
  })

  it('falls back to English for every other language', () => {
    expect(langOf(['fr-FR', 'de'])).toBe('en')
    expect(langOf([])).toBe('en')
  })
})

describe('translate', () => {
  it('fills the named placeholders', () => {
    expect(translate('en', 'note.title', { number: 3 })).toBe('Note 3')
    expect(translate('de', 'pick.screenTitle', { number: 2, width: 1920, height: 1080 })).toBe('Bildschirm 2 (1920 x 1080)')
  })

  it('leaves a placeholder it has no value for', () => {
    expect(translate('en', 'note.title', {})).toBe('Note {number}')
  })
})

describe('plural', () => {
  it('picks one or other by the count', () => {
    expect(plural('en', 'status.sent', 1)).toBe('Sent 1 note. Your assistant can fetch it now.')
    expect(plural('de', 'status.sent', 4)).toBe('4 Notizen gesendet. Dein Assistent kann sie abholen.')
    expect(plural('en', 'note.drawing', 0)).toBe('Drawing, 0 strokes')
  })
})

describe('keyChord', () => {
  it('names the keys the way each language does', () => {
    expect(keyChord('en', ['control', 'shift', 'a'])).toBe('Ctrl+Shift+A')
    expect(keyChord('de', ['ctrl', 'shift', 'pagedown'])).toBe('Strg+Umschalt+Bild ab')
    expect(keyChord('de', ['alt', 'f4'])).toBe('Alt+F4')
  })
})

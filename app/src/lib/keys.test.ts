import { describe, expect, it } from 'vitest'
import { keyChord } from './i18n'
import { shortcuts } from './keys'

describe('shortcuts', () => {
  it('keep the keys 1.x had on Windows and Linux', () => {
    const keys = shortcuts(false)
    expect([keyChord('en', keys.pinboard), keyChord('en', keys.stop)]).toEqual(['Ctrl+Shift+A', 'Ctrl+Alt+Shift+X'])
    expect([keyChord('de', keys.pinboard), keyChord('de', keys.stop)]).toEqual(['Strg+Umschalt+A', 'Strg+Alt+Umschalt+X'])
  })

  it('keep the keys 1.x had on the Mac', () => {
    const keys = shortcuts(true)
    expect([keyChord('en', keys.pinboard, true), keyChord('en', keys.stop, true)]).toEqual(['Cmd+Shift+A', 'Ctrl+Option+Shift+X'])
    expect([keyChord('de', keys.pinboard, true), keyChord('de', keys.stop, true)]).toEqual(['Cmd+Umschalt+A', 'Ctrl+Alt+Umschalt+X'])
  })

  it('name the Mac keys a reporter presses as 1.x did', () => {
    expect(keyChord('en', ['alt', 'meta', 'pageup'], true)).toBe('Option+Cmd+Page Up')
    expect(keyChord('de', ['strg', 'opt', 'command', 'delete'], true)).toBe('Ctrl+Alt+Cmd+Entf')
  })
})

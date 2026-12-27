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
    expect([keyChord('en', keys.pinboard), keyChord('en', keys.stop)]).toEqual(['Cmd+Shift+A', 'Ctrl+Option+Shift+X'])
    expect([keyChord('de', keys.pinboard), keyChord('de', keys.stop)]).toEqual(['Cmd+Umschalt+A', 'Strg+Alt+Umschalt+X'])
  })
})

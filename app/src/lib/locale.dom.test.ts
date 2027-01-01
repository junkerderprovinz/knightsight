// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { lang, pickedLang, setLang, startLang, t } from './locale.svelte'

const root = document.documentElement

beforeEach(() => {
  localStorage.clear()
})

describe('the language of the page', () => {
  it('starts in the language of the system until one is picked', async () => {
    vi.spyOn(navigator, 'languages', 'get').mockReturnValue(['ja-JP', 'en'])
    await startLang()
    expect([lang(), root.lang, root.dir, pickedLang()]).toEqual(['ja', 'ja', 'ltr', null])
    await setLang('fr')
    await startLang()
    expect([lang(), pickedLang()]).toEqual(['fr', 'fr'])
  })

  it('shows the words of a picked language and turns around for one written from the right', async () => {
    await setLang('en')
    const english = t('share.start')
    await setLang('he')
    expect(t('share.start')).not.toBe(english)
    expect(root.dir).toBe('rtl')
    await setLang('en')
    expect(t('share.start')).toBe(english)
    expect(root.dir).toBe('ltr')
  })

  it('follows a pick made in another of its windows', async () => {
    await setLang('en')
    await startLang()
    dispatchEvent(new StorageEvent('storage', { key: 'knightsight-lang', newValue: 'de' }))
    await vi.waitFor(() => expect(lang()).toBe('de'))
  })
})

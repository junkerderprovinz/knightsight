import { describe, expect, it } from 'vitest'
import { de, en } from './strings'

const placeholders = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort()

describe('strings', () => {
  it('has the same keys in German as in English', () => {
    expect(Object.keys(de).sort()).toEqual(Object.keys(en).sort())
  })

  it('fills the same placeholders in both languages', () => {
    for (const key of Object.keys(en) as (keyof typeof en)[]) {
      expect(placeholders(de[key]), key).toEqual(placeholders(en[key]))
    }
  })

  it('pairs every singular with a plural', () => {
    const keys = Object.keys(en)
    for (const key of keys.filter((k) => k.endsWith('.one'))) {
      expect(keys, key).toContain(key.replace(/\.one$/, '.other'))
    }
  })

  it('uses no dashes as punctuation', () => {
    for (const text of [...Object.values(en), ...Object.values(de)]) {
      expect(text).not.toMatch(/[\u2013\u2014]/)
      expect(text).not.toMatch(/\s-\s/)
    }
  })

  it('speaks of Windows only where the desk is set up there', () => {
    const spoken = (Object.keys(en) as (keyof typeof en)[]).filter((key) => key.startsWith('desk.') && key.endsWith('Linux'))
    expect(spoken).not.toEqual([])
    for (const key of spoken) expect(en[key] + de[key], key).not.toContain('Windows')
  })

  it('writes German without semicolons', () => {
    for (const text of Object.values(de)) expect(text).not.toContain(';')
  })
})

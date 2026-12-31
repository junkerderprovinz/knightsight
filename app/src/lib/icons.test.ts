import { readdirSync, readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { dirname } from 'node:path'
import { describe, expect, it } from 'vitest'
import { glyphForKey } from './icons'

const dist = dirname(createRequire(import.meta.url).resolve('@glimstone/svelte'))

const askedKeys = () => {
  const keys = new Set<string>()
  for (const file of readdirSync(dist).filter((f) => f.endsWith('.svelte'))) {
    for (const m of readFileSync(`${dist}/${file}`, 'utf8').matchAll(/glyphFor\("([\w.]+)"\)/g)) keys.add(m[1]!)
  }
  return [...keys]
}

describe('icons', () => {
  it('has a glyph for every key a GlimStone component asks for', () => {
    const keys = askedKeys()
    expect(keys).toContain('settings')
    for (const key of keys) expect(glyphForKey(key), key).toBeDefined()
  })

  it('tells showing the own desk from hiding it without words', () => {
    expect(glyphForKey('desk.show')).toBeDefined()
    expect(glyphForKey('desk.hide')).toBeDefined()
    expect(glyphForKey('desk.show')).not.toBe(glyphForKey('desk.hide'))
  })
})

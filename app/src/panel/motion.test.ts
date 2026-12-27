import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

// An endless animation keeps the window drawing for as long as it runs, so only
// what shows while the assistant is at work may loop.
const WHILE_WORKING = ['.finder-sweep', ".status-dot[data-dot='working']"]

function loopingSelectors(source: string): string[] {
  const rules = source.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/([^{}]+)\{[^{}]*\binfinite\b[^{}]*\}/g)
  return [...rules].map((rule) => (rule[1] ?? '').trim())
}

describe('panel motion', () => {
  it('lets only the working look loop', () => {
    const looping = readdirSync(__dirname)
      .filter((name) => name.endsWith('.svelte'))
      .flatMap((name) => loopingSelectors(readFileSync(join(__dirname, name), 'utf8')))
    expect(looping.filter((selector) => !WHILE_WORKING.includes(selector))).toEqual([])
  })
})

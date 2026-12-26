import { describe, expect, it } from 'vitest'
import { directionFrom, hashFor } from './direction'

describe('directionFrom', () => {
  it('opens A without a hash', () => {
    expect(directionFrom('')).toBe('a')
  })

  it('reads the direction from the hash, in either case', () => {
    expect(directionFrom('#richtung=b')).toBe('b')
    expect(directionFrom('#richtung=C')).toBe('c')
  })

  it('falls back to A for a direction it does not know', () => {
    expect(directionFrom('#richtung=d')).toBe('a')
  })

  it('writes a hash it reads back', () => {
    expect(directionFrom(hashFor('b'))).toBe('b')
  })
})

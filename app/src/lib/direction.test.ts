import { describe, expect, it } from 'vitest'
import { directionFrom, withDirection } from './direction'

describe('directionFrom', () => {
  it('opens A without a parameter', () => {
    expect(directionFrom('')).toBe('a')
  })

  it('reads the direction from the query, in either case', () => {
    expect(directionFrom('?richtung=b')).toBe('b')
    expect(directionFrom('?view=panel&richtung=C')).toBe('c')
  })

  it('reads the direction from the hash when the query has none', () => {
    expect(directionFrom('', '#richtung=c')).toBe('c')
    expect(directionFrom('?richtung=b', '#richtung=c')).toBe('b')
  })

  it('falls back to A for a direction it does not know', () => {
    expect(directionFrom('?richtung=d')).toBe('a')
  })
})

describe('withDirection', () => {
  it('sets the direction and keeps the other parameters', () => {
    expect(withDirection('?view=panel', 'b')).toBe('?view=panel&richtung=b')
    expect(withDirection('?richtung=a', 'c')).toBe('?richtung=c')
  })
})

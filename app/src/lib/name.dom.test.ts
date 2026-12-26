// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { carryOverName, savedName, setName } from './name.svelte'

beforeEach(() => {
  localStorage.clear()
  savedName.value = ''
})

describe('the name on new notes', () => {
  it('comes over from 1.x while none is kept here', async () => {
    await carryOverName(async () => ' Sam ')
    expect(savedName.value).toBe('Sam')
    expect(localStorage.getItem('knightsight-name')).toBe('Sam')
  })

  it('stays as it is once one was kept here, even an empty one', async () => {
    setName('')
    const legacy = vi.fn(async () => 'Sam')
    await carryOverName(legacy)
    expect(legacy).not.toHaveBeenCalled()
    expect(savedName.value).toBe('')
  })

  it('keeps nothing when 1.x had no name', async () => {
    await carryOverName(async () => '')
    expect(localStorage.getItem('knightsight-name')).toBeNull()
  })
})

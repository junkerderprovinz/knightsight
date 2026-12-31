import { describe, expect, it } from 'vitest'
import { createFakeBackend, SCENARIOS, type Delay } from './fake'

// A clock the test moves by hand, so the fake's pauses take no real time.
function clock() {
  let now = 0
  const timers: { at: number; run: () => void }[] = []
  const delay: Delay = (ms, run) => {
    const timer = { at: now + ms, run }
    timers.push(timer)
    return () => {
      const at = timers.indexOf(timer)
      if (at >= 0) timers.splice(at, 1)
    }
  }
  function advance(ms: number): void {
    const until = now + ms
    for (;;) {
      timers.sort((a, b) => a.at - b.at)
      const next = timers[0]
      if (!next || next.at > until) break
      timers.shift()
      now = next.at
      next.run()
    }
    now = until
  }
  return { delay, advance }
}

describe('fake backend', () => {
  it('picks a window after the click on it', async () => {
    const { delay, advance } = clock()
    const fake = createFakeBackend({ delay })
    await fake.pick('window')
    expect(fake.current().picking).toBe(true)
    advance(2000)
    expect(fake.current().picking).toBe(false)
    expect(fake.current().target?.kind).toBe('window')
    expect(fake.current().preview).not.toBeNull()
  })

  it('lets a pick be cancelled', async () => {
    const { delay, advance } = clock()
    const fake = createFakeBackend({ delay })
    await fake.pick('window')
    await fake.cancelPick()
    advance(5000)
    expect(fake.current().target).toBeNull()
  })

  it('works in the share for a while once it starts', async () => {
    const { delay, advance } = clock()
    const fake = createFakeBackend({ delay })
    await fake.pick('region')
    advance(1000)
    await fake.startShare()
    expect(fake.current().shared).toBe(true)
    advance(2000)
    expect(fake.current().working).toEqual({ kind: 'look' })
    advance(60_000)
    expect(fake.current().working).toBeNull()
  })

  it('shows where each click of the work went and forgets it when the share stops', async () => {
    const { delay, advance } = clock()
    const fake = createFakeBackend({ delay })
    fake.scenario('picked')
    await fake.startShare()
    advance(2000)
    expect(fake.current().clicked).toBeNull()
    advance(1400)
    expect(fake.current().working).toEqual({ kind: 'click' })
    const click = fake.current().clicked
    expect(click?.x).toBeGreaterThan(0)
    expect(click?.x).toBeLessThan(1)
    await fake.stopShare()
    expect(fake.current().clicked).toBeNull()
  })

  it('shows a click in the working scenario', () => {
    const fake = createFakeBackend({ delay: clock().delay })
    fake.scenario('working')
    expect(fake.current().clicked).toMatchObject({ x: expect.any(Number), y: expect.any(Number) })
  })

  it('has no name from 1.x', async () => {
    expect(await createFakeBackend().legacyName()).toBe('')
  })

  it('refuses to share without a target', async () => {
    const fake = createFakeBackend({ delay: clock().delay })
    await fake.startShare()
    expect(fake.current().shared).toBe(false)
  })

  it('stops the work when the share stops', async () => {
    const { delay, advance } = clock()
    const fake = createFakeBackend({ delay })
    fake.scenario('shared')
    await fake.startShare()
    advance(2500)
    await fake.stopShare()
    advance(10_000)
    expect(fake.current()).toMatchObject({ shared: false, working: null })
  })

  it('puts a tool down when it is picked again', async () => {
    const fake = createFakeBackend()
    fake.scenario('pinboard')
    await fake.setTool('pin')
    await fake.setTool('pin')
    expect(fake.current().pinboard.tool).toBeNull()
  })

  it('takes a note from a spot to the assistant', async () => {
    const { delay, advance } = clock()
    const fake = createFakeBackend({ delay })
    const seen: number[] = []
    fake.watch((s) => seen.push(s.pinboard.notes.length))
    fake.scenario('shared')
    await fake.togglePinboard()
    await fake.setTool('pin')
    fake.placeSpot()
    const editing = fake.current().pinboard.editing
    expect(editing?.kind).toBe('pin')
    await fake.saveNote(editing!.id, 'Too much space here', 'Sam')
    expect(fake.current().pinboard.notes).toHaveLength(1)
    await fake.sendNotes()
    expect(fake.current().pinboard).toMatchObject({ open: false, notes: [], sent: { notes: 1, approved: false }, fetched: false })
    advance(3000)
    expect(fake.current().pinboard.fetched).toBe(true)
    expect(seen).toContain(1)
  })

  it('approves with or without the open notes', async () => {
    const fake = createFakeBackend({ delay: clock().delay })
    fake.scenario('pinboard')
    await fake.approve(true)
    expect(fake.current().pinboard.sent).toEqual({ notes: 3, approved: true })
    fake.scenario('pinboard')
    await fake.approve(false)
    expect(fake.current().pinboard.sent).toEqual({ notes: 0, approved: true })
  })

  it('keeps the pen within its widths', async () => {
    const fake = createFakeBackend({ delay: clock().delay })
    await fake.setPenWidth(40)
    expect(fake.current().pinboard.penWidth).toBe(24)
    await fake.setPenWidth(0.2)
    expect(fake.current().pinboard.penWidth).toBe(1)
  })

  it('walks the own desk from setup to removal', async () => {
    const { delay, advance } = clock()
    const fake = createFakeBackend({ delay })
    await fake.setUpDesk()
    expect(fake.current().desk.state).toBe('settingUp')
    advance(2500)
    expect(fake.current().desk.state).toBe('closed')
    await fake.openDesk()
    expect(fake.current().desk.state).toBe('opening')
    advance(1500)
    expect(fake.current().desk.state).toBe('open')
    await fake.removeDesk()
    expect(fake.current().desk.state).toBe('open')
    await fake.closeDesk()
    await fake.removeDesk()
    expect(fake.current().desk.state).toBe('absent')
  })

  it('shows the own desk only while it is open and opens it hidden', async () => {
    const { delay, advance } = clock()
    const fake = createFakeBackend({ delay })
    fake.scenario('deskClosed')
    await fake.showDesk(true)
    expect(fake.current().desk).toEqual({ state: 'closed' })
    await fake.openDesk()
    advance(1500)
    expect(fake.current().desk).toEqual({ state: 'open', shown: false })
    await fake.showDesk(true)
    expect(fake.current().desk).toEqual({ state: 'open', shown: true })
    await fake.showDesk(false)
    expect(fake.current().desk).toEqual({ state: 'open', shown: false })
    fake.scenario('deskShown')
    expect(fake.current().desk).toEqual({ state: 'open', shown: true })
  })

  it('opens or removes the own desk after a wrong password', async () => {
    const { delay, advance } = clock()
    const fake = createFakeBackend({ delay })
    fake.scenario('deskSignInFailed')
    expect(fake.current().desk).toEqual({ state: 'failed', reason: 'signIn' })
    await fake.setUpDesk()
    expect(fake.current().desk.state).toBe('failed')
    await fake.openDesk()
    advance(1500)
    expect(fake.current().desk.state).toBe('open')
    fake.scenario('deskSignInFailed')
    await fake.removeDesk()
    expect(fake.current().desk.state).toBe('absent')
  })

  it('has an own desk on Linux that opens without a setup', async () => {
    const { delay, advance } = clock()
    const fake = createFakeBackend({ delay, desk: 'linux' })
    expect(fake.current()).toMatchObject({ desk: { state: 'closed' }, deskNeedsSetup: false })
    fake.scenario('shared')
    expect(fake.current().deskNeedsSetup).toBe(false)
    fake.scenario('deskMissing')
    await fake.openDesk()
    advance(1500)
    expect(fake.current().desk.state).toBe('open')
  })

  it('has no own desk on a Mac', () => {
    expect(createFakeBackend({ desk: 'mac' }).current().desk.state).toBe('unsupported')
  })

  it('reaches every scenario', () => {
    const fake = createFakeBackend({ delay: clock().delay })
    for (const name of SCENARIOS) fake.scenario(name)
    fake.scenario('error')
    expect(fake.current()).toMatchObject({ target: null, error: 'windowClosed' })
    fake.scenario('working')
    expect(fake.current()).toMatchObject({ shared: true, working: { kind: 'type' } })
    fake.scenario('editing')
    expect(fake.current().pinboard.editing?.kind).toBe('drawing')
    fake.scenario('deskFailed')
    expect(fake.current().desk).toEqual({ state: 'failed', reason: 'declined' })
    expect(fake.current().pinboard.editing?.kind).toBe('drawing')
  })
})

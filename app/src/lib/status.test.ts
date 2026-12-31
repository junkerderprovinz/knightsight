import { describe, expect, it } from 'vitest'
import { idleSnapshot, type Note, type Snapshot, type Target } from './backend/types'
import { actionText, controls, deskView, notesText, placed, spotLines, status } from './status'

const window: Target = { kind: 'window', title: 'Editor', width: 800, height: 600 }

function snap(change: Partial<Snapshot> = {}, board: Partial<Snapshot['pinboard']> = {}): Snapshot {
  const base = idleSnapshot('1.2.0')
  return { ...base, ...change, pinboard: { ...base.pinboard, ...board } }
}

describe('status', () => {
  it('asks for a target while nothing is chosen', () => {
    expect(status('en', snap())).toEqual({
      head: 'Nothing chosen yet',
      line: 'Choose what to share.',
      reason: null,
      dot: 'idle',
      badge: { label: 'Not shared', tone: 'neutral' },
    })
  })

  it('tells about notes left from last time', () => {
    expect(status('de', snap({}, { waiting: 2 })).line).toMatch(/^2 Notizen vom letzten Mal warten/)
  })

  it('asks for a click while a window is being picked', () => {
    expect(status('en', snap({ picking: true })).line).toBe('Now click the window you want to share.')
  })

  it('asks for the permissions macOS still waits for', () => {
    expect(status('en', snap({ target: window, missing: { screen: true, input: true } })).line).toBe('Please allow Screen Recording and Accessibility.')
    expect(status('de', snap({ target: window, shared: true, missing: { screen: false, input: true } })).line).toBe('Erlaub bitte Bedienungshilfen.')
  })

  it('names what was chosen until it is shared', () => {
    expect(status('en', snap({ target: window }))).toMatchObject({ head: 'Editor', line: 'Window chosen, not shared yet.', dot: 'idle' })
    expect(status('de', snap({ target: { ...window, kind: 'screen' } })).line).toBe('Bildschirm gewählt, noch nicht freigegeben.')
  })

  it('says what the assistant does while it works', () => {
    const s = status('en', snap({ target: window, shared: true, working: { kind: 'type' } }))
    expect(s.line).toBe('Typing')
    expect(s.dot).toBe('working')
    expect(s.badge).toEqual({ label: 'Working: Typing', tone: 'warn' })
    expect(status('de', snap({ target: window, shared: true, working: { kind: 'type' } })).badge.label).toBe('Arbeitet: Tippt')
  })

  it('puts the open pinboard before the work going on', () => {
    expect(status('en', snap({ target: window, shared: true, working: { kind: 'look' } }, { open: true })).line).toMatch(/^Pinboard on/)
  })

  it('follows sent notes until they are fetched', () => {
    const sent = { sent: { notes: 2, approved: false } }
    expect(status('en', snap({ target: window, shared: true }, sent)).line).toBe('Sent 2 notes. Your assistant can fetch them now.')
    expect(status('en', snap({ target: window, shared: true }, { ...sent, fetched: true })).line).toBe('Your assistant has fetched your notes.')
  })

  it('tells an approval with and without notes apart', () => {
    expect(status('en', snap({ target: window, shared: true }, { sent: { notes: 0, approved: true } })).line).toBe(
      'Approved, everything fits. Your assistant can fetch it now.',
    )
    expect(status('de', snap({ target: window, shared: true }, { sent: { notes: 1, approved: true } })).line).toBe(
      'Abgenommen mit 1 Notiz. Dein Assistent kann sie abholen.',
    )
  })

  it('rests on shared once nothing else goes on', () => {
    expect(status('en', snap({ target: window, shared: true }))).toMatchObject({
      head: 'Editor',
      line: 'Shared. Carry on as usual.',
      dot: 'shared',
      badge: { label: 'Live', tone: 'active' },
    })
  })

  it('says why the pinboard waits once something is chosen', () => {
    expect(status('en', snap({ target: window })).reason).toBe('The pinboard opens once you share.')
  })

  it('says why choosing is off while the share is live', () => {
    expect(status('de', snap({ target: window, shared: true })).reason).toBe('Für ein anderes Ziel beendest du erst die Freigabe.')
  })

  it('leaves the reason out while the assistant works', () => {
    expect(status('en', snap({ target: window, shared: true, working: { kind: 'click' } })).reason).toBeNull()
  })

  it('heads with the silence of the core when it does not answer', () => {
    const s = status('de', snap({ target: window }), 'unreachable')
    expect(s.head).toBe('KnightSight antwortet nicht')
    expect(s.badge.tone).toBe('fail')
  })
})

describe('controls', () => {
  it('waits with Start until something is chosen', () => {
    expect(controls('en', snap()).start).toEqual({ disabled: true, title: 'Choose what to share.' })
    expect(controls('en', snap({ target: window })).start.disabled).toBe(false)
  })

  it('locks every picker while the share is live', () => {
    const pick = controls('en', snap({ target: window, shared: true })).pick
    expect(Object.values(pick).every((p) => p.disabled && p.title === 'Stop sharing first')).toBe(true)
  })

  it('turns choosing and starting off while the core does not answer', () => {
    const can = controls('en', snap({ target: window }), 'unreachable')
    expect(can.pick.region).toEqual({ disabled: true, title: "KnightSight isn't answering" })
    expect(can.start.disabled).toBe(true)
  })

  it('leaves only the window picker on while a window is being picked', () => {
    const pick = controls('en', snap({ picking: true })).pick
    expect([pick.window.disabled, pick.region.disabled, pick.screen.disabled]).toEqual([false, true, true])
  })

  it('opens the pinboard only during a share', () => {
    expect(controls('en', snap({ target: window })).pinboard.disabled).toBe(true)
    expect(controls('en', snap({ target: window, shared: true })).pinboard).toEqual({ disabled: false, title: 'Pinboard (Ctrl+Shift+A)' })
  })
})

describe('actionText', () => {
  it('names a pressed chord in the language of the panel', () => {
    expect(actionText('de', { kind: 'key', keys: ['ctrl', 's'] })).toBe('Drückt gerade Strg+S')
    expect(actionText('en', { kind: 'key' })).toBe('Pressing a key')
    expect(actionText('en', { kind: 'look' })).toBe('Taking a screenshot')
  })

  it('keeps the short present for the badge', () => {
    expect(actionText('en', { kind: 'click' }, 'now')).toBe('Clicking')
    expect(actionText('de', { kind: 'key', keys: ['ctrl', 's'] }, 'now')).toBe('Drückt Strg+S')
  })
})

describe('deskView', () => {
  it('marks the waiting states as busy', () => {
    expect(deskView('en', { state: 'settingUp' }).busy).toBe(true)
    expect(deskView('en', { state: 'opening' }).busy).toBe(true)
    expect(deskView('en', { state: 'open', shown: false })).toEqual({ label: 'Open', tone: 'ok', busy: false })
  })

  it('gives open, failed and setting up tones of their own', () => {
    const tones = (['settingUp', 'opening'] as const).map((state) => deskView('en', { state }).tone)
    tones.push(deskView('en', { state: 'open', shown: false }).tone, deskView('en', { state: 'failed', reason: 'unknown' }).tone)
    expect(new Set(tones).size).toBe(4)
  })

  it('explains a declined Windows prompt', () => {
    const view = deskView('de', { state: 'failed', reason: 'declined' })
    expect(view.tone).toBe('fail')
    expect(view.line).toMatch(/^Die Abfrage von Windows wurde abgelehnt/)
  })

  it.each(['en', 'de'] as const)('names the program a desk lacks (%s)', (lang) => {
    const view = deskView(lang, { state: 'missing', program: 'Xvfb' })
    expect(view.tone).toBe('warn')
    expect(view.line).toContain('Xvfb')
  })

  it('says that the desk did not open rather than that its setup failed', () => {
    const opening = deskView('en', { state: 'failed', reason: 'opening' })
    expect(opening.tone).toBe('fail')
    expect(opening.line).toMatch(/^The desk didn't open/)
  })

  it('says that a PIN does not sign in after a wrong password', () => {
    for (const lang of ['en', 'de'] as const) {
      const view = deskView(lang, { state: 'failed', reason: 'signIn' })
      expect(view.tone).toBe('fail')
      expect(view.line).toContain('PIN')
    }
  })
})

describe('the words for a note', () => {
  const button: Note = { id: 2, text: 'Too small', author: '', spots: [{ kind: 'mark', name: 'Pay, button' }, { kind: 'pin' }], kind: 'mark' }
  const drawing: Note = { id: 5, text: 'Move it here', author: '', spots: [{ kind: 'drawing' }], kind: 'drawing', strokes: 3 }

  it('names each spot, by its element where there is one', () => {
    expect(spotLines('en', button)).toEqual(['Pay, button', 'Pin'])
    expect(spotLines('de', drawing)).toEqual(['Zeichnung, 3 Striche'])
  })

  it('counts what the note marks in the words of its tool', () => {
    expect(placed('en', drawing)).toBe('3 strokes drawn')
    expect(placed('de', { ...drawing, spots: [{ kind: 'pin' }], kind: 'pin' })).toBe('1 Nadel gesetzt')
    expect(placed('en', button)).toBe('2 spots marked')
  })

  it('copies the notes with their numbers and spots', () => {
    expect(notesText('en', 'Checkout page', [button, drawing])).toBe(
      '# Checkout page\n\n## Note 2\n\n- Pay, button\n- Pin\n\nToo small\n\n## Note 5\n\n- Drawing, 3 strokes\n\nMove it here',
    )
  })
})

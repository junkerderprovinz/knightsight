import { describe, expect, it } from 'vitest'
import { idleSnapshot, type Snapshot, type Target } from './backend/types'
import { actionText, deskView, spotText, status } from './status'

const window: Target = { kind: 'window', title: 'Editor', width: 800, height: 600 }

function snap(change: Partial<Snapshot> = {}, board: Partial<Snapshot['pinboard']> = {}): Snapshot {
  const base = idleSnapshot('2.0.0')
  return { ...base, ...change, pinboard: { ...base.pinboard, ...board } }
}

describe('status', () => {
  it('asks for a target while nothing is chosen', () => {
    expect(status('en', snap())).toEqual({ head: 'Nothing chosen yet', line: 'Choose what to share.', dot: 'idle' })
  })

  it('tells about notes left from last time', () => {
    expect(status('de', snap({}, { waiting: 2 })).line).toMatch(/^2 Notizen vom letzten Mal warten/)
  })

  it('asks for a click while a window is being picked', () => {
    expect(status('en', snap({ picking: true })).line).toBe('Now click the window you want to share.')
  })

  it('names what was chosen until it is shared', () => {
    expect(status('en', snap({ target: window }))).toEqual({ head: 'Editor', line: 'Window chosen, not shared yet.', dot: 'idle' })
    expect(status('de', snap({ target: { ...window, kind: 'screen' } })).line).toBe('Bildschirm gewählt, noch nicht freigegeben.')
  })

  it('says what the assistant does while it works', () => {
    const s = status('en', snap({ target: window, shared: true, working: { kind: 'type' } }))
    expect(s.line).toBe('Typing')
    expect(s.dot).toBe('working')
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
    expect(status('en', snap({ target: window, shared: true }))).toEqual({ head: 'Editor', line: 'Shared. Carry on as usual.', dot: 'shared' })
  })
})

describe('actionText', () => {
  it('names a pressed chord in the language of the panel', () => {
    expect(actionText('de', { kind: 'key', keys: ['ctrl', 's'] })).toBe('Drückt gerade Strg+S')
    expect(actionText('en', { kind: 'key' })).toBe('Pressing a key')
    expect(actionText('en', { kind: 'look' })).toBe('Taking a screenshot')
  })
})

describe('deskView', () => {
  it('marks the waiting states as busy', () => {
    expect(deskView('en', { state: 'settingUp' }).busy).toBe(true)
    expect(deskView('en', { state: 'opening' }).busy).toBe(true)
    expect(deskView('en', { state: 'open' })).toEqual({ label: 'Open', tone: 'ok', busy: false })
  })

  it('explains a declined Windows prompt', () => {
    const view = deskView('de', { state: 'failed', reason: 'declined' })
    expect(view.tone).toBe('fail')
    expect(view.line).toMatch(/^Die Abfrage von Windows wurde abgelehnt/)
  })
})

describe('spotText', () => {
  it('counts spots and strokes', () => {
    expect(spotText('en', { id: 1, text: '', author: '', spots: 3, kind: 'pin' })).toBe('3 spots')
    expect(spotText('de', { id: 1, text: '', author: '', spots: 1, kind: 'drawing', strokes: 1 })).toBe('Zeichnung, 1 Strich')
    expect(spotText('en', { id: 1, text: '', author: '', spots: 1, kind: 'area' })).toBe('Area')
  })
})

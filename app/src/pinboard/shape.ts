import type { Solid } from '../lib/backend/types'

// The pinboard's bar and the open note's card each live in a see-through
// window larger than what it draws. The core lets the mouse through wherever
// the page draws nothing, so the page tells it which boxes it draws.

/** Each element as a box in whole pixels, or for one that lets the mouse
 *  through, its children. What has no size takes nothing. */
export function solidsOf(elements: Iterable<Element>, passes: (el: Element) => boolean): Solid[] {
  const solids: Solid[] = []
  const visit = (el: Element) => {
    if (passes(el)) {
      for (const child of el.children) visit(child)
      return
    }
    const box = el.getBoundingClientRect()
    if (box.width <= 0 || box.height <= 0) return
    const x = Math.floor(box.left)
    const y = Math.floor(box.top)
    solids.push({ x, y, width: Math.ceil(box.right) - x, height: Math.ceil(box.bottom) - y })
  }
  for (const el of elements) visit(el)
  return solids
}

/** The bar, which comes first so the core can place it, and what it opens. The room above it
 *  lets the mouse through, and only what stands in it takes the mouse. */
export const BAR = '#pb-bar, .pb-widths, .pb-colours, .pb-room'
/** The note's card, which comes first so the core can place it. */
export const CARD = '.note-card'

// The page's own boxes and whatever GlimStone lifts into the body, such as a tooltip.
function solidsOfPage(app: Element, own: string): Solid[] {
  const drawn = app.querySelectorAll(own)
  const lifted = [...document.body.children].filter((el) => el !== app && el.tagName !== 'SCRIPT')
  return solidsOf([...drawn, ...lifted], (el) => getComputedStyle(el).pointerEvents === 'none')
}

/**
 * Reports the boxes the page draws whenever they change, its own as `own`
 * selects them. While a button is held the whole window takes the mouse, so a
 * drag that leaves the bar, such as on the pen's slider, keeps going.
 */
export function watchShape(app: Element, own: string, report: (solids: Solid[], held: boolean) => void): () => void {
  let held = false
  let last = ''
  let queued = false

  const measure = () => {
    queued = false
    const solids = held ? [{ x: 0, y: 0, width: window.innerWidth, height: window.innerHeight }] : solidsOfPage(app, own)
    const shape = JSON.stringify(solids)
    if (shape === last) return
    last = shape
    report(solids, held)
  }
  const soon = () => {
    if (queued) return
    queued = true
    requestAnimationFrame(measure)
  }
  const press = () => {
    held = true
    measure()
  }
  const release = () => {
    held = false
    measure()
  }
  // A drag of the window by the system swallows the release, so a move
  // without a button ends the hold too.
  const hover = (event: PointerEvent) => {
    if (held && event.buttons === 0) release()
  }

  const changes = new MutationObserver(soon)
  changes.observe(document.body, { childList: true, subtree: true, attributes: true, characterData: true })
  const settled = ['resize', 'transitionend', 'animationend'] as const
  for (const type of settled) window.addEventListener(type, soon, true)
  window.addEventListener('pointerdown', press, true)
  window.addEventListener('pointerup', release, true)
  window.addEventListener('pointercancel', release, true)
  window.addEventListener('pointermove', hover, true)
  measure()

  return () => {
    changes.disconnect()
    for (const type of settled) window.removeEventListener(type, soon, true)
    window.removeEventListener('pointerdown', press, true)
    window.removeEventListener('pointerup', release, true)
    window.removeEventListener('pointercancel', release, true)
    window.removeEventListener('pointermove', hover, true)
  }
}

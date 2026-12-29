// The controls a press must reach. Everything else on a handle moves the window.
const CONTROLS = 'button, input, textarea, select, a, label, [role="slider"], [role="radio"], [role="tab"], [tabindex]:not([tabindex="-1"])'

// A control that also moves the window, such as the grip of the pinboard's bar.
const GRIP = '[data-grip]'

/**
 * Makes an element a handle that moves its window, the way the window bar
 * does: the drag starts on the first move with the button held, so a click
 * stays a click, and a press on one of its controls is left to the control.
 */
export function dragHandle(onDrag: () => void): (node: HTMLElement) => () => void {
  return (node) => {
    let pressed = false
    const down = (event: MouseEvent) => {
      const target = event.target instanceof Element ? event.target : null
      const control = target?.closest(CONTROLS)
      pressed = event.button === 0 && !event.defaultPrevented && (control == null || control.matches(GRIP))
    }
    const move = (event: MouseEvent) => {
      if (!pressed) return
      pressed = false
      if (event.buttons === 1) onDrag()
    }
    const up = () => (pressed = false)
    node.addEventListener('mousedown', down)
    node.addEventListener('mousemove', move)
    node.addEventListener('mouseup', up)
    return () => {
      node.removeEventListener('mousedown', down)
      node.removeEventListener('mousemove', move)
      node.removeEventListener('mouseup', up)
    }
  }
}

import { portalTarget } from '@glimstone/core'
import { useDialogKeys } from '@glimstone/svelte'
import type { Attachment } from 'svelte/attachments'

/**
 * Moves a window into the body. The settings tabs slide with a transform, and
 * a fixed backdrop inside a transformed ancestor is confined to its box.
 */
export const portal: Attachment<HTMLElement> = (node) => {
  // Moving a node takes the focus out of it, and the window inside may have
  // taken it already.
  const focused = document.activeElement
  portalTarget().appendChild(node)
  if (focused instanceof HTMLElement && node.contains(focused)) focused.focus()
  return () => node.remove()
}

/** Escape, the Tab trap and the first focus of a window that is open while it is mounted. Bind the window's ref to `card.el`. */
export function useWindowKeys(onClose: () => void): { el: HTMLDivElement | null } {
  const card = $state<{ el: HTMLDivElement | null }>({ el: null })
  useDialogKeys(
    () => true,
    () => card.el,
    onClose,
  )
  $effect(() => card.el?.focus())
  return card
}

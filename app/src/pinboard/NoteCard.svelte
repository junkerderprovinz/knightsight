<script lang="ts">
  import type { Backend, Snapshot } from '../lib/backend/types'
  import NoteEditor from './NoteEditor.svelte'

  let { snap, act }: { snap: Snapshot; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  const board = $derived(snap.pinboard)
  const note = $derived(board.open ? board.editing : null)

  function noteNumber(id: number): number | null {
    const at = board.notes.findIndex((n) => n.id === id)
    return at < 0 ? null : at + 1
  }

  // The card's window stands beside the note's first mark and is only as large
  // as the card, so the core needs its size to place it.
  function reportSize(card: HTMLElement): () => void {
    const report = () => {
      const box = card.getBoundingClientRect()
      act((b) => b.setCardSize(Math.ceil(box.width), Math.ceil(box.height)))
    }
    const watcher = new ResizeObserver(report)
    watcher.observe(card)
    return () => watcher.disconnect()
  }
</script>

{#if note}
  <div class="note-card" {@attach reportSize}>
    {#key note.id}
      <NoteEditor {note} number={noteNumber(note.id)} {act} />
    {/key}
  </div>
{/if}

<style>
  .note-card {
    width: 29rem;
  }
</style>

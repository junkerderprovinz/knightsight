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
</script>

{#if note}
  <div class="note-room">
    <div class="note-card">
      {#key note.id}
        <NoteEditor {note} number={noteNumber(note.id)} {act} />
      {/key}
    </div>
  </div>
{/if}

<style>
  /* The card's badge stands out over its top edge, and the room keeps it in the window. */
  .note-room {
    padding: var(--space-4);
  }

  .note-card {
    width: 29rem;
  }
</style>

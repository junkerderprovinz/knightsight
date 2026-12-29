<script lang="ts">
  import type { Backend, Snapshot } from '../lib/backend/types'
  import NoteEditor from './NoteEditor.svelte'

  let { snap, act }: { snap: Snapshot; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  const board = $derived(snap.pinboard)
  const note = $derived(board.open ? board.editing : null)
</script>

{#if note}
  <div class="note-room">
    <div class="note-card">
      {#key note.id}
        <NoteEditor {note} title={snap.target?.title ?? ''} saved={board.notes.some((n) => n.id === note.id)} {act} />
      {/key}
    </div>
  </div>
{/if}

<style>
  /* Room for the card's shadow. */
  .note-room {
    padding: 16px;
  }

  .note-card {
    width: 380px;
  }
</style>

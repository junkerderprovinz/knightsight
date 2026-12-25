<script lang="ts">
  import type { Backend, Snapshot } from '../lib/backend/types'
  import ApproveWindow from './ApproveWindow.svelte'
  import NoteEditor from './NoteEditor.svelte'
  import NoteList from './NoteList.svelte'
  import PinboardBar from './PinboardBar.svelte'

  let { snap, act }: { snap: Snapshot; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  const board = $derived(snap.pinboard)
  let asking = $state(false)

  function approve(): void {
    if (board.notes.length === 0) act((b) => b.approve(false))
    else asking = true
  }

  function noteNumber(id: number): number | null {
    const at = board.notes.findIndex((note) => note.id === id)
    return at < 0 ? null : at + 1
  }
</script>

{#if board.open}
  <div class="pinboard">
    <PinboardBar {board} {act} onApprove={approve} />
    <div class="pinboard-cards">
      {#if board.editing}
        {#key board.editing.id}
          <NoteEditor note={board.editing} number={noteNumber(board.editing.id)} {act} />
        {/key}
      {/if}
      {#if board.listOpen}
        <NoteList notes={board.notes} {act} />
      {/if}
    </div>
  </div>
{/if}

{#if asking}
  <ApproveWindow
    onAnswer={(withNotes) => {
      asking = false
      act((b) => b.approve(withNotes))
    }}
    onClose={() => (asking = false)}
  />
{/if}

<style>
  .pinboard {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-4);
  }

  .pinboard-cards {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--space-4);
  }
</style>

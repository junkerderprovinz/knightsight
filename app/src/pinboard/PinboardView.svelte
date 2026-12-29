<script lang="ts">
  import { Slider } from '@glimstone/svelte/Slider'
  import { PEN_MAX, PEN_MIN, type Backend, type Snapshot } from '../lib/backend/types'
  import { t } from '../lib/locale.svelte'
  import ApproveWindow from './ApproveWindow.svelte'
  import NoteList from './NoteList.svelte'
  import PinboardBar from './PinboardBar.svelte'

  let { snap, act }: { snap: Snapshot; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  const board = $derived(snap.pinboard)
  let asking = $state(false)

  function approve(): void {
    if (board.notes.length === 0) act((b) => b.approve(false))
    else asking = true
  }
</script>

{#if board.open}
  <div class={["pinboard", { "is-low": board.low }]}>
    <PinboardBar {board} {act} onApprove={approve} />
    <div class="pinboard-cards">
      {#if board.tool === 'pen'}
        <div class="pen-width">
          <Slider
            label={t('pinboard.penWidth')}
            value={board.penWidth}
            min={PEN_MIN}
            max={PEN_MAX}
            step={1}
            format={(px) => `${px} px`}
            onChange={(px) => act((b) => b.setPenWidth(px))}
          />
        </div>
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
    box-sizing: border-box;
    padding: var(--space-4);
  }

  .pinboard.is-low {
    flex-direction: column-reverse;
  }

  :global(html[data-view='bar']) .pinboard {
    height: 100vh;
  }

  .pen-width {
    box-sizing: border-box;
    flex: none;
    width: 16rem;
    padding: var(--space-4) var(--space-6);
    border-radius: var(--radius-card);
    background: var(--stone-surface);
    box-shadow: var(--elevation-float);
  }

  .pinboard-cards {
    display: flex;
    align-items: flex-end;
    min-height: 0;
    gap: var(--space-4);
  }
</style>

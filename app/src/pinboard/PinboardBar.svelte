<script lang="ts">
  import { Button, HueChoice, IconButton, Kbd, Popover } from '@glimstone/svelte'
  import { hueStyle } from '@glimstone/core'
  import type { Backend, Pinboard } from '../lib/backend/types'
  import { dragHandle } from '../lib/drag'
  import { glyphForKey } from '../lib/icons'
  import { t, words } from '../lib/locale.svelte'

  let { board, act, onApprove }: { board: Pinboard; act: (call: (b: Backend) => Promise<unknown>) => void; onApprove: () => void } = $props()

  const TOOLS = [
    { id: 'mark', label: 'pinboard.mark', tip: 'pinboard.markTip', key: 'N' },
    { id: 'pin', label: 'pinboard.pin', tip: 'pinboard.pinTip', key: 'P' },
    { id: 'area', label: 'pinboard.area', tip: 'pinboard.areaTip', key: 'B' },
    { id: 'pen', label: 'pinboard.pen', tip: 'pinboard.penTip', key: 'S' },
  ] as const

  let paletteButton: HTMLElement | null = $state(null)
  let paletteOpen = $state(false)
  const tint = $derived(hueStyle(board.colour || undefined))
  const tintCss = $derived(tint ? Object.entries(tint).map(([name, value]) => `${name}: ${value}`).join('; ') : undefined)
</script>

<!-- Everything on the bar but its controls is a handle to drag it by, as in 1.x. -->
<div class={["bar", { "is-tinted": tint }]} style={tintCss} role="toolbar" aria-label={t('pinboard.bar')} {@attach dragHandle(() => act((b) => b.startDrag()))}>
  <span class="bar-grip" aria-hidden="true"></span>
  <div class="bar-tools">
    {#each TOOLS as tool (tool.id)}
      <Button
        label={t(tool.label)}
        labelKey={tool.label}
        title={t(tool.tip)}
        tone={board.tool === tool.id ? 'accent' : 'neutral'}
        aria-pressed={board.tool === tool.id}
        onClick={() => act((b) => b.setTool(tool.id))}
      >
        {#snippet after()}<Kbd>{tool.key}</Kbd>{/snippet}
      </Button>
    {/each}
  </div>

  <span class="bar-actions">
    <Button label={t('pinboard.notes')} labelKey="pinboard.notes" title={t('pinboard.notesTip')} aria-expanded={board.listOpen} onClick={() => act((b) => b.toggleNoteList())}>
      {#snippet after()}<span class="bar-count glim-num">{board.notes.length}</span>{/snippet}
    </Button>
    <Button label={t('pinboard.send')} labelKey="pinboard.send" title={t('pinboard.sendTip')} disabled={board.notes.length === 0} onClick={() => act((b) => b.sendNotes())} />
    <Button label={t('pinboard.allGood')} labelKey="pinboard.allGood" title={t('pinboard.allGoodTip')} onClick={onApprove} />
  </span>

  <span class="bar-end">
    <span bind:this={paletteButton}>
      <IconButton tip={t('pinboard.colour')} glyph={glyphForKey('pinboard.colour')!} pressed={paletteOpen} onclick={() => (paletteOpen = !paletteOpen)} />
    </span>
    <IconButton tip={t('pinboard.close')} glyph={glyphForKey('pinboard.close')!} onclick={() => act((b) => b.togglePinboard())} />
  </span>
</div>

<Popover open={paletteOpen} anchor={paletteButton} label={t('pinboard.colour')} onClose={() => (paletteOpen = false)}>
  <HueChoice
    label={t('pinboard.colour')}
    value={board.colour || undefined}
    text={words().hueChoice}
    onChange={(colour) => {
      act((b) => b.setBarColour(colour ?? ''))
      paletteOpen = false
    }}
  />
</Popover>

<style>
  .bar {
    display: flex;
    box-sizing: border-box;
    max-width: 100%;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-card);
    background: var(--stone-surface);
    box-shadow: var(--elevation-float);
  }

  /* Two columns of four dots, as on 1.x's bar. */
  .bar-grip {
    flex: none;
    width: 0.625rem;
    height: 1.25rem;
    margin-inline: var(--space-1);
    background: radial-gradient(circle, currentColor 0 1.5px, transparent 2px) 0 0 / 0.3125rem 0.3125rem;
    color: var(--stone-text-muted);
    cursor: grab;
  }

  .bar.is-tinted {
    --bar-ink: #161616;
    --bar-button: color-mix(in srgb, #fff 48%, var(--item-hue));
    background: var(--item-hue);
    color: var(--bar-ink);
  }

  .bar.is-tinted .bar-grip {
    color: color-mix(in srgb, var(--bar-ink) 45%, transparent);
  }

  .bar.is-tinted .bar-tools :global(.glim-btn),
  .bar.is-tinted .bar-actions :global(.glim-btn) {
    background: var(--bar-button);
    color: var(--bar-ink);
  }

  .bar.is-tinted :global(.glim-btn:is(:hover, [aria-expanded='true'])) {
    background: color-mix(in srgb, #fff 68%, var(--item-hue));
  }

  .bar.is-tinted .bar-tools :global(.glim-btn[aria-pressed='true']) {
    background: color-mix(in srgb, #fff 90%, var(--item-hue));
    box-shadow: 0 0 0 2px var(--bar-ink);
  }

  .bar.is-tinted .bar-end :global(button) {
    color: var(--bar-ink);
  }

  .bar :global(.glim-kbd),
  .bar .bar-count {
    background: var(--stone-surface);
    color: var(--stone-text);
  }

  .bar.is-tinted :global(.glim-kbd),
  .bar.is-tinted .bar-count {
    background: var(--item-hue);
    color: var(--bar-ink);
  }

  .bar-tools,
  .bar-actions {
    display: flex;
    flex: none;
    gap: var(--space-2);
  }

  .bar :global(.glim-btn) {
    white-space: nowrap;
  }

  .bar-count {
    min-width: 1.25rem;
    padding: 0 var(--space-1);
    border-radius: var(--radius-pill);
    font-size: var(--text-meta);
    text-align: center;
  }

  .bar-end {
    display: flex;
    flex: none;
    gap: var(--space-1);
    margin-inline-start: auto;
  }
</style>

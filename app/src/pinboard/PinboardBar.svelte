<script lang="ts">
  import { Button, HueChoice, IconButton, Popover, Selector, type SelectorItem } from '@glimstone/svelte'
  import { Slider } from '@glimstone/svelte/Slider'
  import { hueStyle } from '@glimstone/core'
  import { PEN_MAX, PEN_MIN, type Backend, type Pinboard, type Tool } from '../lib/backend/types'
  import { dragHandle } from '../lib/drag'
  import { glyphForKey, rawSnippet } from '../lib/icons'
  import { t, words } from '../lib/locale.svelte'

  let { board, act, onApprove }: { board: Pinboard; act: (call: (b: Backend) => Promise<unknown>) => void; onApprove: () => void } = $props()

  const TOOLS = [
    { id: 'mark', label: 'pinboard.mark', tip: 'pinboard.markTip' },
    { id: 'pin', label: 'pinboard.pin', tip: 'pinboard.pinTip' },
    { id: 'area', label: 'pinboard.area', tip: 'pinboard.areaTip' },
    { id: 'pen', label: 'pinboard.pen', tip: 'pinboard.penTip' },
  ] as const

  const tools: SelectorItem<Tool>[] = $derived(
    TOOLS.map((tool) => {
      const glyph = glyphForKey(tool.label)
      return { id: tool.id, label: t(tool.label), tip: t(tool.tip), ...(glyph ? { glyph } : {}) }
    }),
  )

  let paletteButton: HTMLElement | null = $state(null)
  let paletteOpen = $state(false)
  const tint = $derived(hueStyle(board.colour || undefined))
  const tintCss = $derived(tint ? Object.entries(tint).map(([name, value]) => `${name}: ${value}`).join('; ') : undefined)
  const swatch = $derived(rawSnippet(`<span class="bar-swatch" aria-hidden="true"></span>`))
</script>

<!-- Everything on the bar but its controls is a handle to drag it by, as in 1.x. -->
<div class={["bar", { "is-tinted": tint }]} style={tintCss} role="toolbar" aria-label={t('pinboard.bar')} {@attach dragHandle(() => act((b) => b.startDrag()))}>
  <span class="bar-grip" aria-hidden="true"></span>
  <div class="bar-tools">
    <Selector items={tools} value={board.tool} label={t('pinboard.bar')} onChange={(tool) => act((b) => b.setTool(tool))} fit />
  </div>

  {#if board.tool === 'pen'}
    <div class="bar-width">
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

  <span class="bar-actions">
    <Button label={t('pinboard.notes')} labelKey="pinboard.notes" title={t('pinboard.notesTip')} tone={board.listOpen ? 'accent' : 'neutral'} onClick={() => act((b) => b.toggleNoteList())}>
      {#snippet after()}<span class="bar-count glim-num">{board.notes.length}</span>{/snippet}
    </Button>
    <Button label={t('pinboard.send')} labelKey="pinboard.send" title={t('pinboard.sendTip')} disabled={board.notes.length === 0} onClick={() => act((b) => b.sendNotes())} />
    <Button label={t('pinboard.allGood')} labelKey="pinboard.allGood" title={t('pinboard.allGoodTip')} tone="accent" onClick={onApprove} />
  </span>

  <span class="bar-end">
    <span bind:this={paletteButton}>
      <IconButton tip={t('pinboard.colour')} glyph={swatch} pressed={paletteOpen} onclick={() => (paletteOpen = !paletteOpen)} />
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

  /* The strip's segments default to the meta size and would sit smaller than
     the buttons beside them. */
  .bar :global(.glim-sel-seg) {
    font-size: var(--text-body);
  }

  .bar.is-tinted {
    background: color-mix(in srgb, var(--item-hue) 28%, var(--stone-surface));
  }

  /* The tools ask for room for their words and give way first: once the words
     do not fit, the strip shows the glyphs alone, so the buttons after it stay
     on the row. */
  .bar-tools {
    flex: 0 1 auto;
    width: 26rem;
    min-width: 7rem;
  }

  .bar-width {
    flex: none;
    width: 12rem;
  }

  .bar-actions {
    display: flex;
    flex: none;
    gap: var(--space-2);
  }

  .bar-actions :global(.glim-btn) {
    white-space: nowrap;
  }

  .bar-count {
    min-width: 1.25rem;
    padding: 0 var(--space-1);
    border-radius: var(--radius-pill);
    background: var(--stone-surface2);
    color: var(--stone-text-sub);
    font-size: var(--text-meta);
    text-align: center;
  }

  .bar-end {
    display: flex;
    flex: none;
    gap: var(--space-1);
    margin-inline-start: auto;
  }

  .bar :global(.bar-swatch) {
    display: block;
    width: 1rem;
    height: 1rem;
    border-radius: 50%;
    background: var(--stone-surface3);
    box-shadow: inset 0 0 0 1px var(--hairline);
  }

  .bar.is-tinted :global(.bar-swatch) {
    background: var(--item-hue);
  }
</style>

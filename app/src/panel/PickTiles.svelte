<script lang="ts">
  import { BusyRing, GlyphTile } from '@glimstone/svelte'
  import type { Snapshot, TargetKind } from '../lib/backend/types'
  import { glyphForKey } from '../lib/icons'
  import { t } from '../lib/locale.svelte'
  import type { Controls } from '../lib/status'
  import type { Act } from './types'

  // The three ways to choose a share, as large tiles for an empty finder.
  let { snap, controls, act, onPick }: { snap: Snapshot; controls: Controls; act: Act; onPick?: () => void } = $props()
  const uid = $props.id()
  const askId = `${uid}-ask`

  const KINDS = [
    { kind: 'window', label: 'pick.window', tip: 'pick.windowTip' },
    { kind: 'region', label: 'pick.region', tip: 'pick.regionTip' },
    { kind: 'screen', label: 'pick.screen', tip: 'pick.screenTip' },
  ] as const

  function pick(kind: TargetKind): void {
    onPick?.()
    act((b) => b.pick(kind))
  }
</script>

<div class="tiles">
  <p class="tiles-ask" id={askId}>{t('share.ask')}</p>
  <div class="tiles-row" role="group" aria-labelledby={askId}>
    {#each KINDS as item (item.kind)}
      {#if item.kind === 'window' && snap.picking}
        <button type="button" class="tile is-busy glim-press" onclick={() => act((b) => b.cancelPick())}>
          <span class="tile-mark"><BusyRing /></span>
          <span class="tile-label">{t('pick.cancel')}</span>
          <span class="tile-tip">{t('status.clickTarget')}</span>
        </button>
      {:else}
        {const control = $derived(controls.pick[item.kind])}
        <button type="button" class="tile glim-press" disabled={control.disabled} title={control.title} onclick={() => pick(item.kind)}>
          <GlyphTile glyph={glyphForKey(item.label)!} class="tile-mark" />
          <span class="tile-label">{t(item.label)}</span>
          <span class="tile-tip">{t(item.tip)}</span>
        </button>
      {/if}
    {/each}
  </div>
</div>

<style>
  .tiles {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-8);
    width: min(100%, 36rem);
    padding: var(--space-8);
    box-sizing: border-box;
  }

  .tiles-ask {
    margin: 0;
    color: var(--stone-text);
    font-size: var(--text-title);
    font-weight: var(--font-weight-strong);
    text-align: center;
  }

  .tiles-row {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-6);
    width: 100%;
  }

  .tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    padding: var(--space-9) var(--space-4) var(--space-8);
    border: 0;
    border-radius: var(--radius-nested);
    background: var(--stone-surface);
    box-shadow: var(--elevation-raised);
    color: var(--stone-text);
    font: inherit;
    text-align: center;
    cursor: pointer;
    transition: background-color var(--motion-control-dur) var(--motion-ease);
  }

  .tile:hover:not(:disabled) {
    background: var(--hover);
  }

  .tile:focus-visible {
    outline: var(--focus-ring-width) solid var(--focus-ring);
    outline-offset: 2px;
  }

  .tile:disabled {
    cursor: default;
    box-shadow: none;
    background: light-dark(rgb(0 0 0 / 0.05), rgb(255 255 255 / 0.06));
    color: color-mix(in srgb, var(--stone-text) 38%, transparent);
  }

  .tile :global(.tile-mark) {
    display: grid;
    place-items: center;
    width: 2.5rem;
    height: 2.5rem;
    margin-bottom: var(--space-2);
  }

  .tile :global(.tile-mark svg) {
    width: 1.5rem;
    height: 1.5rem;
  }

  .tile-label {
    font-size: var(--text-title);
    font-weight: var(--font-weight-strong);
  }

  .tile-tip {
    color: var(--stone-text-sub);
    font-size: var(--text-meta);
    line-height: 1.35;
    text-wrap: balance;
  }

  .tile:disabled .tile-tip {
    color: inherit;
  }

  @media (forced-colors: active) {
    .tile {
      border: 1px solid ButtonText;
    }

    .tile:disabled {
      border-color: GrayText;
      color: GrayText;
    }
  }
</style>

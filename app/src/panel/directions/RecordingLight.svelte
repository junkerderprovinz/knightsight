<script lang="ts">
  import { Badge, Button, Card, Kbd } from '@glimstone/svelte'
  import { keyChord } from '../../lib/i18n'
  import { STOP_KEYS } from '../../lib/keys'
  import { lang, t } from '../../lib/locale.svelte'
  import { controls, deskView, liveLine, status } from '../../lib/status'
  import CoreNotice from '../CoreNotice.svelte'
  import DeskAction from '../DeskAction.svelte'
  import Finder from '../Finder.svelte'
  import PickTiles from '../PickTiles.svelte'
  import StartStop from '../StartStop.svelte'
  import StatusLine from '../StatusLine.svelte'
  import type { DirectionProps } from '../types'

  // C, the recording light: the page shows only what the moment needs, and
  // while the share is live a band and a foot bar light up the whole window.
  let { snap, error, act, onRestart }: DirectionProps = $props()

  const now = $derived(status(lang(), snap, error))
  const can = $derived(controls(lang(), snap, error))
  const desk = $derived(deskView(lang(), snap.desk))
  const stopKeys = $derived(keyChord(lang(), STOP_KEYS))

  let changing = $state(false)
  const choosing = $derived(!snap.target || (changing && !can.change.disabled) || snap.picking)
</script>

{#if snap.shared}
  <span class="rl-band" aria-hidden="true"></span>
{/if}

<div class={['rl', { 'is-live': snap.shared }]}>
  <Card title={t('share.title')} hint={t('share.hint')} hueIndex={0}>
    <div class="rl-body">
      {#if snap.target && !snap.picking}
        <div class="rl-head">
          <h3 class="rl-title" title={now.head}>{now.head}</h3>
          <Badge tone={now.badge.tone} size="large">{now.badge.label}</Badge>
          {#if !snap.shared}
            <span class="rl-change">
              {#if changing}
                <Button label={t('pick.cancel')} labelKey="pick.cancel" tone="subtle" onClick={() => (changing = false)} />
              {:else}
                <Button label={t('share.change')} labelKey="share.change" tone="subtle" disabled={can.change.disabled} title={can.change.title} onClick={() => (changing = true)} />
              {/if}
            </span>
          {/if}
        </div>
      {/if}

      <Finder picture={snap.preview} target={choosing ? null : snap.target} shared={snap.shared} working={snap.working !== null} class="rl-finder">
        {#snippet empty()}
          <PickTiles {snap} controls={can} {act} onPick={() => (changing = false)} />
        {/snippet}
      </Finder>

      <CoreNotice {error} {act} {onRestart} />
      {#if !snap.shared}<StatusLine status={now} />{/if}

      {#if snap.target && !snap.shared && !choosing}
        <div class="rl-start"><StartStop {snap} start={can.start} {act} /></div>
      {/if}
    </div>
  </Card>

  <div class="rl-desk">
    {#if desk.line}<span class="rl-desk-line">{desk.line}</span>{/if}
    <span class="rl-chip" title={t('desk.intro')}>
      <span class="rl-chip-name">{t('desk.title')}</span>
      <Badge tone={desk.tone}>{desk.label}</Badge>
      {#if snap.desk.state !== 'unsupported'}<DeskAction desk={snap.desk} {act} />{/if}
    </span>
  </div>
</div>

{#if snap.shared}
  <footer class="rl-foot">
    <span class="rl-dot" data-working={snap.working !== null} aria-hidden="true"></span>
    <span class="rl-live" aria-live="polite">{liveLine(lang(), snap)}</span>
    <span class="rl-keys" title={t('share.stopKey')}><Kbd>{stopKeys}</Kbd></span>
    <span class="rl-foot-end">
      <Button
        label={t('pinboard.title')}
        labelKey="pinboard.title"
        tone={snap.pinboard.open ? 'accent' : 'neutral'}
        title={can.pinboard.title}
        onClick={() => act((b) => b.togglePinboard())}
      />
      <StartStop {snap} start={can.start} {act} />
    </span>
  </footer>
{/if}

<style>
  .rl {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  /* Room for the bar, so it never covers the last of the page. */
  .rl.is-live {
    padding-bottom: 5rem;
  }

  .rl-body {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  .rl-body :global(.rl-finder) {
    aspect-ratio: 16 / 10;
    max-height: 19.5rem;
  }

  .is-live .rl-body :global(.rl-finder) {
    max-height: 20rem;
  }

  .rl-body:has(:global(.glim-notice)) :global(.rl-finder) {
    max-height: 13rem;
  }

  .rl-head {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    min-width: 0;
  }

  .rl-title {
    min-width: 0;
    margin: 0;
    overflow: hidden;
    color: var(--stone-text);
    font-size: 1.125rem;
    font-weight: var(--font-weight-strong);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rl-change {
    margin-inline-start: auto;
  }

  .rl-start {
    display: flex;
    justify-content: center;
  }

  .rl-start :global(.glim-tip-wrap),
  .rl-start :global(.glim-btn) {
    width: min(100%, 22rem);
  }

  .rl-desk {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-6);
  }

  .rl-desk-line {
    min-width: 0;
    color: var(--stone-text-sub);
    font-size: var(--text-meta);
    text-align: end;
    text-wrap: pretty;
  }

  .rl-chip {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-3) var(--space-3) var(--space-3) var(--space-8);
    border-radius: calc(var(--btn-h) / 2 + var(--space-3));
    background: var(--stone-surface);
    box-shadow: var(--elevation-raised);
  }

  .rl-chip-name {
    color: var(--stone-text-sub);
    font-size: var(--text-body);
    font-weight: var(--font-weight-strong);
  }

  .rl-band {
    position: fixed;
    top: var(--window-bar);
    inset-inline: 0;
    z-index: var(--z-docked);
    height: 0.25rem;
    background: var(--accent);
    box-shadow: 0 0.25rem 0.75rem color-mix(in srgb, var(--accent) 35%, transparent);
    pointer-events: none;
  }

  .rl-foot {
    position: fixed;
    inset-inline: 0;
    bottom: 0;
    z-index: var(--z-docked);
    display: flex;
    align-items: center;
    gap: var(--space-6);
    padding: var(--space-6) var(--page-gutter);
    background: var(--stone-surface);
    border-top: 2px solid var(--accent);
    box-shadow: 0 -0.25rem 1rem light-dark(rgb(0 0 0 / 0.08), rgb(0 0 0 / 0.4));
  }

  .rl-dot {
    flex: none;
    width: 0.625rem;
    height: 0.625rem;
    border-radius: 50%;
    background: var(--accent);
  }

  .rl-dot[data-working='true'] {
    background: var(--status-warn-solid);
    animation: blink 1.4s ease-in-out infinite;
  }

  .rl-live {
    display: -webkit-box;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--stone-text);
    font-size: var(--text-body);
    font-weight: var(--font-weight-strong);
    line-height: 1.35;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .rl-keys {
    flex: none;
  }

  .rl-foot-end {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-4);
  }

  .rl-foot-end :global(.glim-btn.start-stop) {
    --btn-h: 2.5rem;
  }

  @keyframes blink {
    50% {
      box-shadow: 0 0 0 0.3rem color-mix(in srgb, var(--status-warn-solid) 30%, transparent);
    }
  }

  :global(:root[data-motion='off']) .rl-dot {
    animation: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .rl-dot {
      animation: none;
    }
  }

  @media (max-width: 48rem) {
    .rl-keys {
      display: none;
    }
  }

  @media (forced-colors: active) {
    .rl-band,
    .rl-dot,
    .rl-dot[data-working='true'] {
      forced-color-adjust: none;
      background: Highlight;
      animation: none;
    }

    .rl-foot {
      border-top-color: Highlight;
    }
  }
</style>

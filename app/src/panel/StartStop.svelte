<script lang="ts">
  import { Button } from '@glimstone/svelte'
  import type { Snapshot } from '../lib/backend/types'
  import { keyChord } from '../lib/i18n'
  import { STOP_KEYS } from '../lib/keys'
  import { lang, t } from '../lib/locale.svelte'
  import type { Control } from '../lib/status'
  import type { Act } from './types'

  // The one large button of the page. While the share is live it turns into
  // Stop with a live look of its own, so it never reads as just another button.
  let { snap, start, act }: { snap: Snapshot; start: Control; act: Act } = $props()
</script>

{#if snap.shared}
  <Button label={t('share.stop')} labelKey="share.stop" title={t('share.stopTip', { keys: keyChord(lang(), STOP_KEYS) })} class="start-stop is-live" onClick={() => act((b) => b.stopShare())}>
    {#snippet after()}<span class="live-dot" aria-hidden="true"></span>{/snippet}
  </Button>
{:else}
  <Button
    label={t('share.start')}
    labelKey="share.start"
    tone="accent"
    class="start-stop"
    disabled={start.disabled}
    title={start.title}
    onClick={() => act((b) => b.startShare())}
  />
{/if}

<style>
  :global(.glim-btn.start-stop) {
    --btn-h: 2.75rem;
    min-width: 0;
    font-size: var(--text-title);
  }

  /* The :is() weighs as much as a state, so the live fill holds against
     GlimStone's hover and press fills. */
  :global(.glim-btn.start-stop.is-live:is(*, :hover, :active)) {
    position: relative;
    padding-inline: 2.5rem;
    background-color: color-mix(in srgb, var(--accent) 16%, var(--stone-surface));
    box-shadow: inset 0 0 0 2px var(--accent);
    color: var(--stone-text);
  }

  :global(.glim-btn.start-stop.is-live:hover) {
    background-color: color-mix(in srgb, var(--accent) 28%, var(--stone-surface));
  }

  /* The dot keeps to the button's edge, apart from the words and the glyph. It
     pulses a few times as the share starts, then stays: a share can run for hours,
     and an endless pulse keeps the window drawing all that time. */
  :global(.start-stop .live-dot) {
    position: absolute;
    inset-inline-start: 1rem;
    top: 50%;
    translate: 0 -50%;
    width: 0.625rem;
    height: 0.625rem;
    border-radius: 50%;
    background: var(--accent-ink);
    animation: live 2s ease-in-out 3;
  }

  @keyframes live {
    50% {
      box-shadow: 0 0 0 0.25rem color-mix(in srgb, var(--accent) 45%, transparent);
    }
  }

  :global(:root[data-motion='off'] .start-stop .live-dot) {
    animation: none;
  }

  @media (prefers-reduced-motion: reduce) {
    :global(.start-stop .live-dot) {
      animation: none;
    }
  }

  @media (forced-colors: active) {
    :global(.glim-btn.start-stop.is-live) {
      border: 2px solid Highlight;
    }

    :global(.start-stop .live-dot) {
      forced-color-adjust: none;
      background: Highlight;
    }
  }
</style>

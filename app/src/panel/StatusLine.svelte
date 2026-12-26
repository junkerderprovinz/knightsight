<script lang="ts">
  import type { Status } from '../lib/status'

  // The line under the share. It always holds room for `lines` lines, so the
  // controls below it stay put while the words change.
  let { status, lines = 2 }: { status: Status; lines?: number } = $props()
</script>

<p class="status-line" style:--lines={lines} aria-live="polite">
  <span class="status-dot" data-dot={status.dot} aria-hidden="true"></span>
  <span>
    {status.line}
    {#if status.reason}<span class="status-reason">{status.reason}</span>{/if}
  </span>
</p>

<style>
  .status-line {
    --leading: 1.45;
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    min-height: calc(var(--lines) * var(--leading) * 1em);
    margin: 0;
    color: var(--stone-text);
    font-size: var(--text-body);
    line-height: var(--leading);
    text-wrap: pretty;
  }

  .status-reason {
    color: var(--stone-text-sub);
  }

  /* The margin is as wide as the pulse ring, so the ring never runs into the
     words. */
  .status-dot {
    flex: none;
    margin-inline: 0.3rem;
    width: 0.5rem;
    height: 0.5rem;
    border-radius: 50%;
    background: var(--stone-text-muted);
    transform: translateY(-0.05rem);
    transition: background-color var(--motion-content-dur) var(--motion-ease);
  }

  .status-dot[data-dot='shared'] {
    background: var(--accent);
  }

  .status-dot[data-dot='working'] {
    background: var(--status-warn-solid);
    animation: pulse 1.4s ease-in-out infinite;
  }

  @keyframes pulse {
    50% {
      box-shadow: 0 0 0 0.3rem color-mix(in srgb, var(--status-warn-solid) 30%, transparent);
      background: var(--accent);
    }
  }

  :global(:root[data-motion='off']) .status-dot {
    animation: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .status-dot {
      animation: none;
    }
  }

  /* A dot is a background, which a Windows contrast theme drops. */
  @media (forced-colors: active) {
    .status-dot {
      forced-color-adjust: none;
      background: GrayText;
    }

    .status-dot:is([data-dot='shared'], [data-dot='working']) {
      background: Highlight;
      animation: none;
    }
  }
</style>

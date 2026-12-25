<script lang="ts">
  import { t } from '../lib/locale.svelte'

  // The share itself, grey while it is only chosen and in colour once it is
  // shared. The corners breathe until the share starts, then lock on, and a
  // line sweeps over the picture while the assistant works.
  let { picture, chosen, shared, working }: { picture: string | null; chosen: boolean; shared: boolean; working: boolean } = $props()
</script>

<div class={["finder", { "is-chosen": chosen, "is-shared": shared }]}>
  {#if chosen && picture}
    <div class="finder-shot">
      <img src={picture} alt={t('share.preview')} />
      {#if working}<span class="finder-sweep" aria-hidden="true"></span>{/if}
    </div>
  {:else}
    <span class="finder-empty">{t('share.noTarget')}</span>
  {/if}
  <span class="finder-corners" aria-hidden="true">
    <i></i><i></i><i></i><i></i>
  </span>
</div>

<style>
  .finder {
    --inset: 1.125rem;
    position: relative;
    display: grid;
    place-items: center;
    aspect-ratio: 16 / 10;
    width: 100%;
    border-radius: var(--radius-nested);
    background: var(--stone-surface2);
    box-shadow: var(--field-sink);
    overflow: hidden;
  }

  .finder-empty {
    color: var(--stone-text-muted);
    font-size: var(--text-body);
  }

  .finder-shot {
    position: relative;
    width: calc(100% - 2.25rem);
    height: calc(100% - 2.25rem);
    display: grid;
    place-items: center;
  }

  .finder-shot img {
    max-width: 100%;
    max-height: 100%;
    border-radius: 0.3rem;
    filter: grayscale(1);
    opacity: 0.55;
    transform: scale(0.94);
    transition:
      filter var(--motion-content-dur) var(--motion-ease),
      opacity var(--motion-content-dur) var(--motion-ease),
      transform var(--motion-content-dur) var(--motion-ease);
  }

  .is-shared .finder-shot img {
    filter: none;
    opacity: 1;
    transform: none;
  }

  .finder-sweep {
    position: absolute;
    inset-inline: 0;
    top: 0;
    height: 2px;
    background: linear-gradient(90deg, transparent, var(--accent), transparent);
    animation: sweep 1.6s linear infinite;
  }

  .finder-corners {
    position: absolute;
    inset: var(--inset);
    pointer-events: none;
    transition: inset calc(var(--motion-content-dur) * 3) var(--motion-spring);
  }

  .is-shared .finder-corners {
    --inset: 0.5rem;
  }

  .is-chosen:not(.is-shared) .finder-corners {
    animation: breathe 2.4s ease-in-out infinite;
  }

  .finder-corners i {
    position: absolute;
    width: 1.25rem;
    height: 1.25rem;
    border: 2px solid var(--stone-text-muted);
    transition: border-color var(--motion-content-dur) var(--motion-ease);
  }

  .is-shared .finder-corners i {
    border-color: var(--accent);
  }

  .finder-corners i:nth-child(1) {
    top: 0;
    left: 0;
    border-right: 0;
    border-bottom: 0;
    border-top-left-radius: 0.375rem;
  }

  .finder-corners i:nth-child(2) {
    top: 0;
    right: 0;
    border-left: 0;
    border-bottom: 0;
    border-top-right-radius: 0.375rem;
  }

  .finder-corners i:nth-child(3) {
    bottom: 0;
    left: 0;
    border-right: 0;
    border-top: 0;
    border-bottom-left-radius: 0.375rem;
  }

  .finder-corners i:nth-child(4) {
    bottom: 0;
    right: 0;
    border-left: 0;
    border-top: 0;
    border-bottom-right-radius: 0.375rem;
  }

  @keyframes breathe {
    50% {
      inset: calc(var(--inset) + 0.375rem);
    }
  }

  @keyframes sweep {
    0% {
      top: 0;
      opacity: 0;
    }
    15%,
    85% {
      opacity: 1;
    }
    100% {
      top: 100%;
      opacity: 0;
    }
  }

  :global(:root[data-motion='off']) .finder-corners,
  :global(:root[data-motion='off']) .finder-sweep {
    animation: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .finder-corners,
    .finder-sweep {
      animation: none;
    }
  }
</style>

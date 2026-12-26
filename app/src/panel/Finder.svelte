<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Target } from '../lib/backend/types'
  import { t } from '../lib/locale.svelte'

  // The share itself, grey while it is only chosen and in colour once it is
  // shared. The corners stand off the picture and frame it: they breathe until
  // the share starts, then lock on, and a line sweeps over the picture while the
  // assistant works. The parent gives the finder its size.
  let {
    picture,
    alt,
    target,
    shared,
    working,
    empty,
    caption,
    class: className,
  }: {
    picture: string | null
    /** Says what the picture shows, the share by default. */
    alt?: string
    target: Target | null
    shared: boolean
    working: boolean
    /** What stands in the finder while nothing is chosen. */
    empty?: Snippet
    /** A strip along the bottom edge, under the picture. */
    caption?: Snippet
    class?: string
  } = $props()

  const ratio = $derived(target && target.height > 0 ? target.width / target.height : 16 / 10)
</script>

<div class={['finder', className, { 'is-chosen': target, 'is-shared': shared }]}>
  <div class="finder-stage">
    {#if target && picture}
      <div class="finder-frame" style:--ratio={ratio}>
        <img src={picture} alt={alt ?? t('share.preview')} />
        {#if working}<span class="finder-sweep" aria-hidden="true"></span>{/if}
        <span class="finder-corners" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
      </div>
    {:else if empty}
      {@render empty()}
    {:else}
      <span class="finder-empty">{t('share.noTarget')}</span>
    {/if}
  </div>
  {#if caption}
    <div class="finder-caption">{@render caption()}</div>
  {/if}
</div>

<style>
  .finder {
    display: flex;
    flex-direction: column;
    min-width: 0;
    border-radius: var(--radius-nested);
    background: var(--stone-surface2);
    box-shadow: var(--field-sink);
    overflow: hidden;
  }

  .finder-stage {
    --room: 2.75rem;
    container-type: size;
    flex: 1;
    min-height: 0;
    display: grid;
    place-items: center;
  }

  /* As large as the stage allows at the share's own proportions, with room
     around it for the corners. */
  .finder-frame {
    position: relative;
    width: min(100cqw - var(--room), (100cqh - var(--room)) * var(--ratio));
    aspect-ratio: var(--ratio);
  }

  .finder-frame img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    border-radius: 0.25rem;
    filter: grayscale(1);
    opacity: 0.6;
    transition:
      filter var(--motion-content-dur) var(--motion-ease),
      opacity var(--motion-content-dur) var(--motion-ease);
  }

  .is-shared .finder-frame img {
    filter: none;
    opacity: 1;
  }

  .finder-empty {
    color: var(--stone-text-sub);
    font-size: var(--text-body);
  }

  .finder-caption {
    display: flex;
    align-items: center;
    gap: var(--space-6);
    min-height: 2.75rem;
    padding: var(--space-3) var(--space-8);
    background: var(--stone-surface);
    border-top: 1px solid var(--hairline);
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
    --reach: 0.625rem;
    position: absolute;
    inset: calc(var(--reach) * -1);
    pointer-events: none;
    transition: inset calc(var(--motion-content-dur) * 3) var(--motion-spring);
  }

  .is-shared .finder-corners {
    --reach: 0.375rem;
  }

  .is-chosen:not(.is-shared) .finder-corners {
    animation: breathe 2.4s ease-in-out infinite;
  }

  .finder-corners i {
    position: absolute;
    width: 1.125rem;
    height: 1.125rem;
    border: 2px solid var(--stone-text-sub);
    transition: border-color var(--motion-content-dur) var(--motion-ease);
  }

  .is-shared .finder-corners i {
    border-width: 3px;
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
      inset: calc(var(--reach) * -1 - 0.25rem);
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

  @media (forced-colors: active) {
    .finder-corners i {
      forced-color-adjust: none;
      border-color: CanvasText;
    }

    .is-shared .finder-corners i {
      border-color: Highlight;
    }

    .finder-sweep {
      forced-color-adjust: none;
      background: Highlight;
    }
  }
</style>

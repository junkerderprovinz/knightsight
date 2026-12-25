<script lang="ts">
  import { Button, Card, Notice } from '@glimstone/svelte'
  import type { Backend, ErrorCode, Snapshot, TargetKind } from '../lib/backend/types'
  import { lang, t, words } from '../lib/locale.svelte'
  import { status } from '../lib/status'
  import Finder from './Finder.svelte'

  let { snap, error, act }: { snap: Snapshot; error: ErrorCode | null; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  const now = $derived(status(lang(), snap))
  const chosen = $derived(snap.target !== null)
  const picks: { kind: TargetKind; label: 'pick.window' | 'pick.region' | 'pick.screen'; tip: 'pick.windowTip' | 'pick.regionTip' | 'pick.screenTip' }[] = [
    { kind: 'window', label: 'pick.window', tip: 'pick.windowTip' },
    { kind: 'region', label: 'pick.region', tip: 'pick.regionTip' },
    { kind: 'screen', label: 'pick.screen', tip: 'pick.screenTip' },
  ]
</script>

<Card title={t('share.title')} hint={t('share.hint')} hueIndex={0}>
  <div class="share">
    <Finder picture={snap.preview} {chosen} shared={snap.shared} working={snap.working !== null} />
    <div class="share-side">
      <div class="share-status" aria-live="polite">
        <span class="share-head" title={now.head}>{now.head}</span>
        <span class="share-line"><span class="share-dot" data-dot={now.dot} aria-hidden="true"></span>{now.line}</span>
      </div>

      {#if error}
        <Notice tone="fail" text={words().notice} onDismiss={error === 'unreachable' ? undefined : () => act((b) => b.dismissError())}>
          {t(`error.${error}`)}
        </Notice>
      {/if}

      <div class="share-actions">
        {#each picks as pick (pick.kind)}
          {#if pick.kind === 'window' && snap.picking}
            <Button label={t('pick.cancel')} labelKey="pick.cancel" busy onClick={() => act((b) => b.cancelPick())} />
          {:else}
            <Button
              label={t(pick.label)}
              labelKey={pick.label}
              title={snap.shared ? t('pick.lockedTip') : t(pick.tip)}
              disabled={snap.shared || (snap.picking && pick.kind !== 'window')}
              onClick={() => act((b) => b.pick(pick.kind))}
            />
          {/if}
        {/each}
        <Button
          label={t('pinboard.title')}
          labelKey="pinboard.title"
          tone={snap.pinboard.open ? 'accent' : 'neutral'}
          title={snap.shared ? t('pinboard.tip') : t('pinboard.offTip')}
          disabled={!snap.shared}
          onClick={() => act((b) => b.togglePinboard())}
        />
        {#if snap.shared}
          <Button label={t('share.stop')} labelKey="share.stop" title={t('share.stopTip')} class="share-toggle is-live" onClick={() => act((b) => b.stopShare())} />
        {:else}
          <Button label={t('share.start')} labelKey="share.start" tone="accent" class="share-toggle" disabled={!chosen} onClick={() => act((b) => b.startShare())} />
        {/if}
      </div>
    </div>
  </div>
</Card>

<style>
  .share {
    display: grid;
    grid-template-columns: minmax(11rem, 14rem) 1fr;
    gap: var(--space-6);
    align-items: start;
  }

  .share-side {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .share-status {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .share-head {
    font-size: var(--text-title);
    font-weight: var(--font-weight-strong);
    letter-spacing: var(--tracking-title, normal);
    color: var(--stone-text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .share-line {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    color: var(--stone-text-sub);
    font-size: var(--text-body);
    text-wrap: pretty;
  }

  .share-dot {
    flex: none;
    width: 0.5rem;
    height: 0.5rem;
    border-radius: 50%;
    background: var(--stone-text-muted);
    transform: translateY(-0.05rem);
    transition: background-color var(--motion-content-dur) var(--motion-ease);
  }

  .share-dot[data-dot='shared'] {
    background: var(--accent);
  }

  .share-dot[data-dot='working'] {
    background: var(--status-warn-solid);
    animation: pulse 1.4s ease-in-out infinite;
  }

  /* One grid for both rows, so a button keeps its width when it is disabled
     and GlimStone boxes it in a span for its tip. */
  .share-actions {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-2);
  }

  .share-actions > :global(.glim-tip-wrap) {
    display: flex;
  }

  .share-actions :global(.glim-btn) {
    width: 100%;
    min-width: 0;
  }

  .share-actions :global(.share-toggle),
  .share-actions > :global(.glim-tip-wrap:has(.share-toggle)) {
    grid-column: span 2;
  }

  @keyframes pulse {
    50% {
      box-shadow: 0 0 0 0.3rem color-mix(in srgb, var(--status-warn-solid) 30%, transparent);
      background: var(--accent);
    }
  }

  :global(:root[data-motion='off']) .share-dot {
    animation: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .share-dot {
      animation: none;
    }
  }

  @media (max-width: 40rem) {
    .share {
      grid-template-columns: 1fr;
    }
  }
</style>

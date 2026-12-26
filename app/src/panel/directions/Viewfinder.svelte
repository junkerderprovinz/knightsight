<script lang="ts">
  import { Badge, Button, Card, Selector, type SelectorItem } from '@glimstone/svelte'
  import type { TargetKind } from '../../lib/backend/types'
  import { glyphForKey } from '../../lib/icons'
  import { lang, t } from '../../lib/locale.svelte'
  import { controls, deskView, status } from '../../lib/status'
  import CoreNotice from '../CoreNotice.svelte'
  import DeskAction from '../DeskAction.svelte'
  import Finder from '../Finder.svelte'
  import StartStop from '../StartStop.svelte'
  import StatusLine from '../StatusLine.svelte'
  import type { DirectionProps } from '../types'

  // A, the big viewfinder: the share fills the card, a strip under it names it
  // and its state, and one row below holds everything to do with it.
  let { snap, error, act, onRestart }: DirectionProps = $props()

  const now = $derived(status(lang(), snap, error))
  const can = $derived(controls(lang(), snap, error))
  const desk = $derived(deskView(lang(), snap.desk))
  const regionGlyph = glyphForKey('pick.region')!

  const KINDS = [
    { id: 'window', label: 'pick.window' },
    { id: 'region', label: 'pick.region' },
    { id: 'screen', label: 'pick.screen' },
  ] as const

  const kinds: SelectorItem<TargetKind>[] = $derived(
    KINDS.map((kind) => ({
      id: kind.id,
      label: t(kind.label),
      glyph: glyphForKey(kind.label),
      disabled: can.pick[kind.id].disabled,
      title: can.pick[kind.id].title,
    })),
  )
</script>

<Card title={t('share.title')} hint={t('share.hint')} hueIndex={0}>
  <div class="vf">
    <Finder picture={snap.preview} target={snap.target} shared={snap.shared} working={snap.working !== null} class="vf-finder">
      {#snippet empty()}
        <span class="vf-empty">
          <span class="vf-empty-mark">{@render regionGlyph()}</span>
          {t('share.ask')}
        </span>
      {/snippet}
      {#snippet caption()}
        <span class="vf-title" title={now.head}>{now.head}</span>
        <Badge tone={now.badge.tone} size="large">{now.badge.label}</Badge>
      {/snippet}
    </Finder>

    <CoreNotice {error} {act} {onRestart} />
    <StatusLine status={now} />

    <div class="vf-row">
      <Selector
        items={kinds}
        value={snap.target?.kind ?? null}
        label={t('pick.kind')}
        disabled={snap.shared || error === 'unreachable'}
        onPress={(kind) => act((b) => b.pick(kind))}
        buttonHeight
        inline
      />
      {#if snap.picking}
        <Button label={t('pick.cancel')} labelKey="pick.cancel" busy onClick={() => act((b) => b.cancelPick())} />
      {:else}
        <Button
          label={t('pinboard.title')}
          labelKey="pinboard.title"
          tone={snap.pinboard.open ? 'accent' : 'neutral'}
          title={can.pinboard.title}
          disabled={can.pinboard.disabled}
          onClick={() => act((b) => b.togglePinboard())}
        />
      {/if}
      <span class="vf-go"><StartStop {snap} start={can.start} {act} /></span>
    </div>
  </div>
</Card>

<Card title={t('desk.title')} hint={t('desk.intro')} hueIndex={1}>
  <div class="vf-desk">
    <Badge tone={desk.tone} size="large">{desk.label}</Badge>
    <span class="vf-desk-line">{desk.line ?? t('desk.hint')}</span>
    {#if snap.desk.state !== 'unsupported'}<DeskAction desk={snap.desk} {act} />{/if}
  </div>
</Card>

<style>
  .vf {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  .vf :global(.vf-finder) {
    aspect-ratio: 16 / 10;
    max-height: 18rem;
  }

  .vf:has(:global(.glim-notice)) :global(.vf-finder) {
    max-height: 12.5rem;
  }

  .vf-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-6);
    color: var(--stone-text-sub);
    font-size: var(--text-title);
  }

  .vf-empty-mark :global(svg) {
    display: block;
    width: 2.5rem;
    height: 2.5rem;
    color: var(--stone-text-muted);
  }

  .vf-title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--stone-text);
    font-size: var(--text-title);
    font-weight: var(--font-weight-strong);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Every control of the row stands as tall as Start, so the row reads as one. */
  .vf-row {
    --btn-h: 2.75rem;
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  .vf-row :global(.glim-sel-seg) {
    font-size: var(--text-body);
  }

  .vf-go {
    display: flex;
    flex: 1;
    min-width: 10rem;
  }

  .vf-go :global(.glim-tip-wrap),
  .vf-go :global(.glim-btn) {
    flex: 1;
    width: 100%;
  }

  /* Under a Windows contrast theme the chosen segment loses its words once
     the strip is disabled, which would hide what is shared. */
  @media (forced-colors: active) {
    .vf-row :global(.glim-sel-seg[aria-selected='true']:disabled) {
      forced-color-adjust: none;
      color: Highlight;
    }
  }

  .vf-desk {
    display: flex;
    align-items: center;
    gap: var(--space-6);
    min-height: var(--btn-h);
  }

  .vf-desk-line {
    flex: 1;
    min-width: 0;
    color: var(--stone-text-sub);
    font-size: var(--text-body);
    line-height: 1.4;
    text-wrap: pretty;
  }
</style>

<script lang="ts">
  import { Badge, BusyRing, Button, Card, Selector, type SelectorItem } from '@glimstone/svelte'
  import deskSketch from '../assets/desk-sketch.svg?url'
  import { deskAtRest, type Target, type TargetKind } from '../lib/backend/types'
  import * as G from '../lib/glyphs'
  import { glyph, glyphForKey } from '../lib/icons'
  import { lang, t } from '../lib/locale.svelte'
  import { controls, deskView, status, type Status } from '../lib/status'
  import CoreNotice from './CoreNotice.svelte'
  import DeskAction from './DeskAction.svelte'
  import Finder from './Finder.svelte'
  import StartStop from './StartStop.svelte'
  import StatusLine from './StatusLine.svelte'
  import type { MainPageProps } from './types'

  // Two ways of working side by side: in the foreground on your own screen, or
  // in the background on a desk of the assistant's own. Both areas are built the
  // same, so the page reads as a choice, and Start sits under both.
  let { snap, error, act, onRestart }: MainPageProps = $props()

  const now = $derived(status(lang(), snap, error))
  const can = $derived(controls(lang(), snap, error))
  const desk = $derived(deskView(lang(), snap.desk))
  const regionGlyph = glyphForKey('pick.region')!
  const deskGlyph = glyph(G.IconDesktop)

  // The core sends no picture of the desk, so a sketch stands in for it at the
  // share's proportions.
  const DESK_SCREEN: Target = { kind: 'screen', title: '', width: 16, height: 10 }
  const deskShown = $derived(deskAtRest(snap.desk) || snap.desk.state === 'opening' || snap.desk.state === 'open')
  const deskLive = $derived(snap.desk.state === 'open')

  const deskWords = $derived(
    (
      {
        windows: { intro: 'desk.intro', hint: 'desk.hint', closed: 'desk.closedLine' },
        linux: { intro: 'desk.introLinux', hint: 'desk.hintScreen', closed: 'desk.closedLineReady' },
        mac: { intro: 'desk.introMac', hint: 'desk.hintScreen', closed: 'desk.closedLineReady' },
      } as const
    )[snap.deskOn],
  )

  const deskStatus: Status = $derived({
    head: t('desk.title'),
    line: desk.line ?? (deskLive ? t('desk.openLine') : snap.desk.state === 'closed' ? t(deskWords.closed) : t(deskWords.hint)),
    reason: null,
    dot: deskLive ? 'shared' : 'idle',
    badge: { label: desk.label, tone: desk.tone },
  })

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

<div class="vf">
  <CoreNotice {error} {act} {onRestart} />

  <div class="vf-modes">
    <div class={['vf-mode', { 'is-live': snap.shared }]}>
      <Card title={t('mode.foreground')} hint={t('share.hint')} hueIndex={0}>
        <div class="vf-body">
          <p class="vf-line">{t('mode.foregroundLine')}</p>
          <Finder picture={snap.preview} target={snap.target} shared={snap.shared} working={snap.working !== null} clicked={snap.clicked} class="vf-finder">
            {#snippet empty()}
              <span class="vf-empty">
                <span class="vf-empty-mark">{@render regionGlyph()}</span>
                {t('share.ask')}
              </span>
            {/snippet}
            {#snippet caption()}
              <span class="vf-title" title={now.head}>{now.head}</span>
              <Badge tone={now.badge.tone}>{now.badge.label}</Badge>
            {/snippet}
          </Finder>
          <StatusLine status={now} />
          <div class="vf-controls">
            {#if snap.picking}
              <Button label={t('pick.cancel')} labelKey="pick.cancel" busy onClick={() => act((b) => b.cancelPick())} />
            {:else}
              <Selector
                items={kinds}
                value={snap.target?.kind ?? null}
                label={t('pick.kind')}
                disabled={snap.shared || error === 'unreachable'}
                onPress={(kind) => act((b) => b.pick(kind))}
                buttonHeight
                equalWidth
              />
            {/if}
          </div>
        </div>
      </Card>
    </div>

    <div class={['vf-mode', { 'is-live': deskLive }]}>
      <Card title={t('mode.background')} hint={t(deskWords.intro)} hueIndex={1}>
        <div class="vf-body">
          <p class="vf-line">{t('mode.backgroundLine')}</p>
          <Finder picture={deskSketch} alt="" target={deskShown ? DESK_SCREEN : null} shared={deskLive} working={false} class="vf-finder">
            {#snippet empty()}
              <span class="vf-empty">
                {#if snap.desk.state === 'settingUp'}
                  <span class="vf-empty-mark"><BusyRing size="large" delay={0} /></span>
                  {desk.label}
                {:else}
                  <span class="vf-empty-mark">{@render deskGlyph()}</span>
                  {snap.desk.state === 'unsupported' ? desk.label : t('desk.ask')}
                {/if}
              </span>
            {/snippet}
            {#snippet caption()}
              <span class="vf-title">{t('desk.title')}</span>
              <Badge tone={desk.tone}>{desk.label}</Badge>
            {/snippet}
          </Finder>
          <StatusLine status={deskStatus} />
          <div class="vf-controls">
            {#if snap.desk.state !== 'unsupported'}<DeskAction desk={snap.desk} needsSetup={snap.deskOn === 'windows'} {act} />{/if}
          </div>
        </div>
      </Card>
    </div>
  </div>

  <div class="vf-go">
    <span class="vf-start"><StartStop {snap} start={can.start} {act} /></span>
    <span class="vf-board"><Button
      label={t('pinboard.title')}
      labelKey="pinboard.title"
      tone={snap.pinboard.open ? 'accent' : 'neutral'}
      title={can.pinboard.title}
      disabled={can.pinboard.disabled}
      onClick={() => act((b) => b.togglePinboard())}
    /></span>
  </div>
</div>

<style>
  .vf {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .vf-modes {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-8);
  }

  .vf-mode {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .vf-mode > :global(.glim-panel) {
    flex: 1;
    transition: box-shadow var(--motion-content-dur) var(--motion-ease);
  }

  /* The card sets its own hue, so the ring takes the accent from there. */
  .vf-mode.is-live > :global(.glim-panel) {
    box-shadow:
      0 0 0 2px var(--accent),
      var(--elevation-raised);
  }

  .vf-body {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    height: 100%;
  }

  .vf-line {
    min-height: calc(2 * 1.45em);
    margin: 0;
    color: var(--stone-text-sub);
    font-size: var(--text-body);
    line-height: 1.45;
    text-wrap: pretty;
  }

  .vf-body :global(.vf-finder) {
    height: 17rem;
  }

  .vf:has(:global(.glim-notice)) :global(.vf-finder) {
    height: 11.5rem;
  }

  .vf-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-6);
    padding-inline: var(--space-8);
    color: var(--stone-text-sub);
    font-size: var(--text-body);
    text-align: center;
    text-wrap: balance;
  }

  .vf-empty-mark :global(svg) {
    display: block;
    width: 2.25rem;
    height: 2.25rem;
    color: var(--stone-text-muted);
  }

  .vf-title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--stone-text);
    font-size: var(--text-body);
    font-weight: var(--font-weight-strong);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .vf-body :global(.finder-caption .glim-badge) {
    flex: none;
    white-space: nowrap;
  }

  /* Pinned to the foot of the card, so both areas end on the same line however
     long their words run. */
  .vf-controls {
    --btn-h: 2.5rem;
    display: flex;
    align-items: center;
    min-height: var(--btn-h);
    margin-top: auto;
  }

  /* The desk's main button spans the row as the strip does on the other side,
     so the two areas keep one shape. */
  .vf-controls :global(.glim-sel),
  .vf-controls :global(.desk-action),
  .vf-controls :global(.desk-action > :last-child) {
    flex: 1;
  }

  .vf-controls :global(.desk-action > :last-child .glim-btn),
  .vf-controls :global(.desk-action > .glim-btn:last-child) {
    width: 100%;
  }

  .vf-go {
    --btn-h: 3.25rem;
    display: flex;
    gap: var(--space-6);
  }

  .vf-start,
  .vf-board {
    display: flex;
  }

  .vf-start {
    flex: 1;
  }

  .vf-board {
    flex: none;
    width: 12rem;
  }

  .vf-go :global(.glim-tip-wrap) {
    display: flex;
    flex: 1;
  }

  .vf-go :global(.glim-btn) {
    flex: 1;
    width: 100%;
    font-size: var(--text-title);
  }

  .vf-go :global(.glim-btn.start-stop) {
    --btn-h: 3.25rem;
  }

  /* Under a Windows contrast theme the chosen segment loses its words once
     the strip is disabled, which would hide what is shared. */
  @media (forced-colors: active) {
    .vf-controls :global(.glim-sel-seg[aria-selected='true']:disabled) {
      forced-color-adjust: none;
      color: Highlight;
    }

    .vf-mode.is-live > :global(.glim-panel) {
      outline: 2px solid Highlight;
    }
  }

  @media (max-width: 40rem) {
    .vf-modes {
      grid-template-columns: 1fr;
    }
  }
</style>

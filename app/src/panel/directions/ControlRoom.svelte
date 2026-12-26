<script lang="ts">
  import { Badge, Button, Card, InfoBubble } from '@glimstone/svelte'
  import { actionGlyph } from '../../lib/icons'
  import { lang, t } from '../../lib/locale.svelte'
  import { actionText, controls, deskView, status } from '../../lib/status'
  import CoreNotice from '../CoreNotice.svelte'
  import DeskAction from '../DeskAction.svelte'
  import Finder from '../Finder.svelte'
  import PickTiles from '../PickTiles.svelte'
  import StartStop from '../StartStop.svelte'
  import StatusLine from '../StatusLine.svelte'
  import type { DirectionProps } from '../types'

  // B, the control room: the share on the left, and on the right what it is,
  // what the assistant just did and the one button that starts or ends it.
  let { snap, error, act, steps, onRestart }: DirectionProps = $props()

  const now = $derived(status(lang(), snap, error))
  const can = $derived(controls(lang(), snap, error))
  const desk = $derived(deskView(lang(), snap.desk))

  const uid = $props.id()
  const stepsId = `${uid}-steps`
  let changing = $state(false)
  const choosing = $derived(!snap.target || (changing && !can.change.disabled) || snap.picking)
</script>

<Card title={t('share.title')} hint={t('share.hint')} hueIndex={0}>
  <div class="cr">
    <Finder picture={snap.preview} target={choosing ? null : snap.target} shared={snap.shared} working={snap.working !== null} class="cr-finder">
      {#snippet empty()}
        <PickTiles {snap} controls={can} {act} onPick={() => (changing = false)} />
      {/snippet}
    </Finder>

    <div class="cr-side">
      <section class="cr-status">
        <div class="cr-head">
          <h3 class="cr-title" title={now.head}>{now.head}</h3>
          <Badge tone={now.badge.tone} size="large">{now.badge.label}</Badge>
        </div>
        {#if snap.target && !snap.picking && !snap.shared}
          <div class="cr-change">
            {#if changing}
              <Button label={t('pick.cancel')} labelKey="pick.cancel" tone="subtle" onClick={() => (changing = false)} />
            {:else}
              <Button label={t('share.change')} labelKey="share.change" tone="subtle" disabled={can.change.disabled} title={can.change.title} onClick={() => (changing = true)} />
            {/if}
          </div>
        {/if}
        <StatusLine status={now} />
      </section>

      <CoreNotice {error} {act} {onRestart} />

      <section class="cr-steps" aria-labelledby={stepsId}>
        <h4 class="cr-steps-title" id={stepsId}>{t('steps.title')}</h4>
        {#if steps.length}
          <ol class="cr-step-list">
            {#each steps as step, index (step.id)}
              {const live = $derived(index === 0 && snap.working !== null)}
              {const mark = $derived(actionGlyph(step.action.kind))}
              <li class={['cr-step', { 'is-live': live }]}>
                <span class="cr-step-mark">{@render mark()}</span>
                <span class="cr-step-text">{actionText(lang(), step.action, live ? 'now' : 'step')}</span>
              </li>
            {/each}
          </ol>
        {:else}
          <p class="cr-steps-empty">{t('steps.empty')}</p>
        {/if}
      </section>

      <div class="cr-go">
        <Button
          label={t('pinboard.title')}
          labelKey="pinboard.title"
          tone={snap.pinboard.open ? 'accent' : 'neutral'}
          title={can.pinboard.title}
          disabled={can.pinboard.disabled}
          onClick={() => act((b) => b.togglePinboard())}
        />
        <StartStop {snap} start={can.start} {act} />
      </div>

      <div class="cr-desk">
        <span class="cr-desk-about">
          <span class="cr-desk-name">{t('desk.title')}<InfoBubble tip={t('desk.intro')} /></span>
          <Badge tone={desk.tone}>{desk.label}</Badge>
        </span>
        {#if snap.desk.state !== 'unsupported'}<DeskAction desk={snap.desk} {act} />{/if}
      </div>
      {#if desk.line && snap.desk.state !== 'unsupported'}<p class="cr-desk-line">{desk.line}</p>{/if}
    </div>
  </div>
</Card>

<style>
  .cr {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(15.5rem, 2fr);
    gap: var(--space-9);
  }

  .cr :global(.cr-finder) {
    min-height: 28rem;
  }

  .cr-side {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    min-width: 0;
  }

  .cr-status {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .cr-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3) var(--space-4);
  }

  .cr-title {
    min-width: 0;
    max-width: 100%;
    margin: 0;
    overflow: hidden;
    color: var(--stone-text);
    font-size: 1.125rem;
    font-weight: var(--font-weight-strong);
    line-height: 1.3;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cr-change {
    display: flex;
  }

  .cr-steps {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding-top: var(--space-6);
    border-top: 1px solid var(--hairline);
  }

  .cr-steps-title {
    margin: 0;
    color: var(--stone-text-sub);
    font-size: var(--text-meta);
    font-weight: var(--font-weight-strong);
  }

  .cr-step-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .cr-step {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    min-height: 1.75rem;
    color: var(--stone-text-sub);
    font-size: var(--text-body);
  }

  .cr-step.is-live {
    color: var(--stone-text);
    font-weight: var(--font-weight-strong);
  }

  .cr-step-mark {
    display: grid;
    flex: none;
    place-items: center;
    width: 1.75rem;
    height: 1.75rem;
    border-radius: var(--radius-control);
    background: var(--stone-surface2);
  }

  .cr-step.is-live .cr-step-mark {
    background: color-mix(in srgb, var(--accent) 22%, var(--stone-surface2));
    color: var(--accent-ink);
  }

  .cr-step-mark :global(svg) {
    width: 1rem;
    height: 1rem;
  }

  .cr-step-text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cr-steps-empty {
    margin: 0;
    color: var(--stone-text-muted);
    font-size: var(--text-body);
  }

  /* Pinned to the foot of the column, so it stays put while the steps above
     it come and go. */
  .cr-go {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin-top: auto;
  }

  .cr-go :global(.glim-tip-wrap) {
    display: flex;
  }

  .cr-go :global(.glim-btn) {
    width: 100%;
  }

  .cr-desk {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding-top: var(--space-6);
    border-top: 1px solid var(--hairline);
  }

  .cr-desk-about {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2);
    min-width: 0;
  }

  .cr-desk-about :global(.glim-badge) {
    white-space: nowrap;
  }

  .cr-desk-name {
    display: inline-flex;
    white-space: nowrap;
    align-items: center;
    gap: var(--space-2);
    color: var(--stone-text);
    font-size: var(--text-body);
    font-weight: var(--font-weight-strong);
  }

  .cr-desk-line {
    margin: calc(var(--space-3) * -1) 0 0;
    color: var(--stone-text-sub);
    font-size: var(--text-meta);
    line-height: 1.4;
  }

  @media (max-width: 46rem) {
    .cr {
      grid-template-columns: 1fr;
    }
  }

  @media (forced-colors: active) {
    .cr-step.is-live .cr-step-mark {
      forced-color-adjust: none;
      background: Highlight;
      color: HighlightText;
    }
  }
</style>

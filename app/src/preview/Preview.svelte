<script lang="ts">
  import { Button, Card, Selector } from '@glimstone/svelte'
  import type { FakeBackend, Scenario } from '../lib/backend/fake'
  import type { Backend, ErrorCode, Snapshot } from '../lib/backend/types'
  import Verdicts from './Verdicts.svelte'
  import { DEFAULT_DIRECTION, DIRECTIONS, directionFrom, hashFor, type Direction } from '../lib/direction'
  import type { Lang } from '../lib/i18n'
  import type { Step } from '../lib/steps'
  import type { Key } from '../lib/strings'
  import { lang, setLang, t } from '../lib/locale.svelte'
  import PinboardView from '../pinboard/PinboardView.svelte'
  import Shell from '../Shell.svelte'

  // The browser preview: the panel in a window of its real size, and beside it
  // a way to every state and direction, and the pinboard as it floats over the
  // share.
  let {
    snap,
    error,
    backend,
    act,
    steps = [],
  }: { snap: Snapshot; error: ErrorCode | null; backend: Backend | null; act: (call: (b: Backend) => Promise<unknown>) => void; steps?: Step[] } = $props()

  const fake = $derived(backend?.kind === 'fake' ? (backend as FakeBackend) : null)

  let direction = $state<Direction>(typeof location === 'undefined' ? DEFAULT_DIRECTION : directionFrom(location.hash))

  $effect(() => {
    if (!location.hash) history.replaceState(history.state, '', hashFor(direction))
    const follow = () => (direction = directionFrom(location.hash))
    addEventListener('hashchange', follow)
    return () => removeEventListener('hashchange', follow)
  })

  function setDirection(next: Direction): void {
    location.hash = hashFor(next)
  }

  const GROUPS: { title: Key; scenarios: Scenario[] }[] = [
    { title: 'share.title', scenarios: ['empty', 'waiting', 'picking', 'picked', 'shared', 'working', 'error', 'unreachable'] },
    { title: 'pinboard.title', scenarios: ['pinboard', 'editing', 'list', 'sent', 'fetched', 'approved'] },
    { title: 'desk.title', scenarios: ['deskAbsent', 'deskSettingUp', 'deskClosed', 'deskOpen', 'deskFailed', 'deskUnsupported'] },
  ]
</script>

<div class="preview">
  <div class="preview-window">
    <Shell {snap} {error} {backend} {act} {steps} {direction} frame onRestart={() => fake?.scenario('empty')} />
  </div>

  <aside class="preview-side">
    <Card title={t('preview.title')} hint={t('preview.hint')}>
      <div class="preview-controls">
        <section class="preview-group">
          <h3 class="preview-group-title">{t('preview.direction')}</h3>
          <Selector
            items={DIRECTIONS.map((id) => ({ id, label: t(`preview.direction${id.toUpperCase() as Uppercase<Direction>}`) }))}
            value={direction}
            label={t('preview.direction')}
            onChange={setDirection}
            inline
          />
          <Verdicts {direction} />
        </section>
        <Selector
          items={[
            { id: 'en', label: 'English' },
            { id: 'de', label: 'Deutsch' },
          ]}
          value={lang()}
          label={t('preview.language')}
          onChange={(next) => setLang(next as Lang)}
          inline
        />
        {#each GROUPS as group (group.title)}
          <section class="preview-group">
            <h3 class="preview-group-title">{t(group.title)}</h3>
            <div class="preview-group-buttons">
              {#each group.scenarios as scenario (scenario)}
                <Button label={t(`preview.${scenario}`)} labelKey={null} keepLabel onClick={() => fake?.scenario(scenario)} />
              {/each}
              {#if group.title === 'pinboard.title' && snap.pinboard.open}
                <Button label={t('preview.placeSpot', { tool: t(`pinboard.${snap.pinboard.tool}`) })} labelKey={null} keepLabel onClick={() => fake?.placeSpot()} />
              {/if}
            </div>
          </section>
        {/each}
      </div>
    </Card>

    <section class="preview-stage" aria-label={t('preview.stage')}>
      <span class="preview-stage-caption">{t('preview.stage')}</span>
      <PinboardView {snap} {act} />
      {#if snap.shared && snap.preview}
        <img class="preview-share" src={snap.preview} alt="" />
      {:else}
        <p class="preview-share-empty">{t('preview.stageEmpty')}</p>
      {/if}
    </section>
  </aside>
</div>

<style>
  .preview {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--space-8);
    padding: var(--space-8);
  }

  /* A transform makes the window bar, which is fixed, stand at the top of this
     box instead of the page, as it does at the top of the real window. */
  .preview-window {
    transform: translateZ(0);
    flex: none;
    width: 56.25rem;
    max-width: 100%;
    height: 45rem;
    overflow: auto;
    box-sizing: border-box;
    padding-top: var(--window-bar);
    border-radius: var(--radius-card);
    background: var(--stone-ground);
    box-shadow: var(--elevation-modal);
  }

  .preview-side {
    flex: 1 1 28rem;
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    min-width: 0;
  }

  .preview-controls,
  .preview-group,
  .preview-stage {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .preview-group {
    gap: var(--space-2);
  }

  .preview-group-title,
  .preview-stage-caption {
    margin: 0;
    font-size: var(--text-meta);
    font-weight: var(--font-weight-strong);
    color: var(--stone-text-sub);
  }

  .preview-group-buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  /* The sketch stands for another app on the desktop, so it keeps its own
     light colours in the dark theme. */
  .preview-share {
    display: block;
    width: 100%;
    aspect-ratio: 16 / 10;
    object-fit: cover;
    border-radius: var(--radius-card);
    box-shadow: var(--elevation-float);
  }

  .preview-share-empty {
    margin: 0;
    padding: var(--space-6);
    border: 1px dashed var(--hairline);
    border-radius: var(--radius-card);
    color: var(--stone-text-muted);
    font-size: var(--text-body);
    text-align: center;
  }

  :global(body:has(.preview)) {
    padding-top: 0;
  }
</style>

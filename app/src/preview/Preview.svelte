<script lang="ts">
  import { Button, Card, Selector } from '@glimstone/svelte'
  import type { FakeBackend, Scenario } from '../lib/backend/fake'
  import type { Backend, ErrorCode, Snapshot } from '../lib/backend/types'
  import type { Lang } from '../lib/i18n'
  import type { Key } from '../lib/strings'
  import { lang, setLang, t } from '../lib/locale.svelte'
  import NoteCard from '../pinboard/NoteCard.svelte'
  import PinboardView from '../pinboard/PinboardView.svelte'
  import Shell from '../Shell.svelte'

  // The browser preview: the panel in a window of its real size, and beside it
  // a way to every state and the pinboard as it floats over the share.
  let { snap, error, backend, act }: { snap: Snapshot; error: ErrorCode | null; backend: Backend | null; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  const fake = $derived(backend?.kind === 'fake' ? (backend as FakeBackend) : null)

  const GROUPS: { title: Key; scenarios: Scenario[] }[] = [
    { title: 'share.title', scenarios: ['empty', 'waiting', 'picking', 'picked', 'shared', 'working', 'error', 'unreachable'] },
    { title: 'pinboard.title', scenarios: ['pinboard', 'editing', 'list', 'sent', 'fetched', 'approved'] },
    { title: 'desk.title', scenarios: ['deskAbsent', 'deskSettingUp', 'deskClosed', 'deskOpen', 'deskShown', 'deskFailed', 'deskSignInFailed', 'deskOpeningFailed', 'deskLinux', 'deskMac', 'deskMissing', 'deskUnsupported'] },
  ]
</script>

<div class="preview">
  <div class="preview-window">
    <Shell {snap} {error} {backend} {act} frame onRestart={() => fake?.scenario('empty')} />
  </div>

  <aside class="preview-side">
    <Card title={t('preview.title')} hint={t('preview.hint')}>
      <div class="preview-controls">
        <Selector
          items={[
            { id: 'en', label: 'English' },
            { id: 'de', label: 'Deutsch' },
          ]}
          value={lang()}
          label={t('preview.language')}
          onChange={(next) => setLang(next as Lang)}
        />
        {#each GROUPS as group (group.title)}
          <section class="preview-group">
            <h3 class="preview-group-title">{t(group.title)}</h3>
            <div class="preview-group-buttons">
              {#each group.scenarios as scenario (scenario)}
                <Button label={t(`preview.${scenario}`)} labelKey={null} keepLabel onClick={() => fake?.scenario(scenario)} />
              {/each}
              {#if group.title === 'pinboard.title' && snap.pinboard.open && snap.pinboard.tool}
                <Button label={t('preview.placeSpot', { tool: t(`pinboard.${snap.pinboard.tool}`) })} labelKey={null} keepLabel onClick={() => fake?.placeSpot()} />
              {/if}
            </div>
          </section>
        {/each}
      </div>
    </Card>

    <section class="preview-stage" aria-label={t('preview.stage')}>
      <span class="preview-stage-caption">{t('preview.stage')}</span>
      {#if snap.shared && snap.preview}
        <div class="preview-desktop">
          <img class="preview-share" src={snap.preview} alt="" />
          <div class="preview-card"><NoteCard {snap} {act} /></div>
          <div class="preview-bar"><PinboardView {snap} {act} /></div>
        </div>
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

  .preview-window {
    flex: none;
    width: 56.25rem;
    max-width: 100%;
    height: 45rem;
    overflow: auto;
    box-sizing: border-box;
    border-radius: var(--radius-card);
    background: var(--stone-ground);
    box-shadow: var(--elevation-modal);
  }

  .preview-side {
    flex: 1 1 80rem;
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

  .preview-desktop {
    position: relative;
  }

  .preview-bar {
    position: absolute;
    inset-inline: 0;
    bottom: 0;
    display: flex;
    height: 35rem;
  }

  .preview-card {
    position: absolute;
    inset-block-start: var(--space-8);
    inset-inline-end: var(--space-8);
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

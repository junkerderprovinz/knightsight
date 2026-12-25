<script lang="ts">
  import { Button, Card, Selector } from '@glimstone/svelte'
  import type { FakeBackend, Scenario } from '../lib/backend/fake'
  import type { Backend, ErrorCode, Snapshot } from '../lib/backend/types'
  import type { Lang } from '../lib/i18n'
  import { lang, setLang, t } from '../lib/locale.svelte'
  import PinboardView from '../pinboard/PinboardView.svelte'
  import Shell from '../Shell.svelte'

  // The browser preview: the panel in a window of its real size, and beside it
  // a way to every state and the pinboard as it floats over the share.
  let { snap, error, backend, act }: { snap: Snapshot; error: ErrorCode | null; backend: Backend | null; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  const fake = $derived(backend?.kind === 'fake' ? (backend as FakeBackend) : null)

  const GROUPS: { scenarios: Scenario[] }[] = [
    { scenarios: ['empty', 'waiting', 'picking', 'picked', 'shared', 'working', 'error', 'unreachable'] },
    { scenarios: ['pinboard', 'editing', 'list', 'sent', 'fetched', 'approved'] },
    { scenarios: ['deskAbsent', 'deskSettingUp', 'deskClosed', 'deskOpen', 'deskFailed', 'deskUnsupported'] },
  ]
</script>

<div class="preview">
  <div class="preview-window">
    <Shell {snap} {error} {backend} {act} frame />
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
          inline
        />
        {#each GROUPS as group, i (i)}
          <div class="preview-group">
            {#each group.scenarios as scenario (scenario)}
              <Button label={scenario} labelKey={null} keepLabel onClick={() => fake?.scenario(scenario)} />
            {/each}
          </div>
        {/each}
        {#if snap.pinboard.open}
          <Button label={`placeSpot (${snap.pinboard.tool})`} labelKey={null} keepLabel onClick={() => fake?.placeSpot()} />
        {/if}
      </div>
    </Card>

    <div class="preview-share" style:background-image={snap.shared && snap.preview ? `url("${snap.preview}")` : undefined}>
      <PinboardView {snap} {act} />
    </div>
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
    width: 52rem;
    max-width: 100%;
    height: 40rem;
    overflow: auto;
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
  .preview-group {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .preview-controls {
    flex-direction: column;
    gap: var(--space-4);
  }

  .preview-share {
    min-height: 24rem;
    padding: var(--space-6);
    border-radius: var(--radius-card);
    background: var(--stone-surface2) center / cover no-repeat;
  }

  :global(body:has(.preview)) {
    padding-top: 0;
  }
</style>

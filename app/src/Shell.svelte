<script lang="ts">
  import { PageHead } from '@glimstone/svelte'
  import logoSvg from './assets/logo-knightsight.svg?raw'
  import type { Backend, ErrorCode, Snapshot } from './lib/backend/types'
  import { dragHandle } from './lib/drag'
  import { rawSnippet } from './lib/icons'
  import { t, words } from './lib/locale.svelte'
  import MainPage from './panel/MainPage.svelte'
  import type { Act } from './panel/types'
  import Settings from './settings/Settings.svelte'
  import WindowButtons from './WindowButtons.svelte'

  let {
    snap,
    error,
    backend,
    act,
    frame,
    onRestart,
  }: {
    snap: Snapshot
    error: ErrorCode | null
    backend: Backend | null
    act: Act
    frame: boolean
    onRestart?: () => void
  } = $props()

  const logo = rawSnippet(logoSvg)
  let page = $state<'main' | 'settings'>('main')
  let maximised = $state(false)
  const toggleMaximise = () => act(async (b) => (maximised = await b.toggleMaximise()))
</script>

<main class="shell">
  {#key page}
    <div class="page glim-page-enter">
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="head" {@attach frame && dragHandle(() => act((b) => b.startDrag()))} ondblclick={(e) => frame && !(e.target as Element).closest('button, a') && toggleMaximise()}>
        {#if page === 'main'}
          <PageHead title="KnightSight" {logo} sidebar={false} text={words().pageHead} onSettings={() => (page = 'settings')} />
        {:else}
          <PageHead title={t('nav.settings')} sidebar={false} text={words().pageHead} onBack={() => (page = 'main')} />
        {/if}
        {#if frame}
          <WindowButtons
            {maximised}
            text={{ minimise: t('window.minimise'), maximise: t('window.maximise'), restore: t('window.restore'), close: t('window.close') }}
            onMinimise={() => act((b) => b.minimise())}
            onToggleMaximise={toggleMaximise}
            onClose={() => act((b) => b.close())}
          />
        {/if}
      </div>
      {#if page === 'main'}
        <MainPage {snap} {error} {act} {onRestart} />
      {:else}
        <Settings version={snap.version} panel={snap.window} {backend} {act} />
      {/if}
    </div>
  {/key}
</main>

<style>
  .shell {
    padding: var(--page-gutter);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    user-select: none;
  }

  .head > :global(.glim-page-head) {
    flex: 1;
  }

  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }
</style>

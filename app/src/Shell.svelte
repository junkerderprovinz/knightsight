<script lang="ts">
  import { PageHead, WindowBar } from '@glimstone/svelte'
  import logoSvg from './assets/logo.svg?raw'
  import type { Backend, ErrorCode, Snapshot } from './lib/backend/types'
  import { rawSnippet } from './lib/icons'
  import { t, words } from './lib/locale.svelte'
  import DeskCard from './panel/DeskCard.svelte'
  import ShareCard from './panel/ShareCard.svelte'
  import Settings from './settings/Settings.svelte'

  let {
    snap,
    error,
    backend,
    act,
    frame,
  }: { snap: Snapshot; error: ErrorCode | null; backend: Backend | null; act: (call: (b: Backend) => Promise<unknown>) => void; frame: boolean } = $props()

  const logo = rawSnippet(logoSvg)
  let page = $state<'main' | 'settings'>('main')
  let maximised = $state(false)
</script>

{#if frame}
  <WindowBar
    appName="KnightSight"
    {maximised}
    text={{ minimise: t('window.minimise'), maximise: t('window.maximise'), restore: t('window.restore'), close: t('window.close') }}
    onMinimise={() => act((b) => b.minimise())}
    onToggleMaximise={() => act(async (b) => (maximised = await b.toggleMaximise()))}
    onClose={() => act((b) => b.close())}
    onDragStart={() => act((b) => b.startDrag())}
  />
{/if}

<main class="shell">
  {#if page === 'main'}
    <div class="page glim-page-enter">
      <PageHead title="KnightSight" {logo} sidebar={false} text={words().pageHead} onSettings={() => (page = 'settings')} />
      <ShareCard {snap} {error} {act} />
      <DeskCard desk={snap.desk} {act} />
    </div>
  {:else}
    <div class="page glim-page-enter">
      <PageHead title={t('nav.settings')} sidebar={false} text={words().pageHead} onBack={() => (page = 'main')} />
      <Settings version={snap.version} {backend} {act} />
    </div>
  {/if}
</main>

<style>
  .shell {
    padding: var(--page-gutter);
  }

  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }
</style>

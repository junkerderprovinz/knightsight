<script lang="ts">
  import { PageHead, WindowBar } from '@glimstone/svelte'
  import logoSvg from './assets/logo-a.svg?raw'
  import type { Backend, ErrorCode, Snapshot } from './lib/backend/types'
  import { DEFAULT_DIRECTION, type Direction } from './lib/direction'
  import { rawSnippet } from './lib/icons'
  import { t, words } from './lib/locale.svelte'
  import type { Step } from './lib/steps'
  import ControlRoom from './panel/directions/ControlRoom.svelte'
  import RecordingLight from './panel/directions/RecordingLight.svelte'
  import Viewfinder from './panel/directions/Viewfinder.svelte'
  import type { Act } from './panel/types'
  import Settings from './settings/Settings.svelte'

  let {
    snap,
    error,
    backend,
    act,
    frame,
    steps = [],
    direction = DEFAULT_DIRECTION,
    onRestart,
  }: {
    snap: Snapshot
    error: ErrorCode | null
    backend: Backend | null
    act: Act
    frame: boolean
    steps?: Step[]
    direction?: Direction
    onRestart?: () => void
  } = $props()

  const logo = rawSnippet(logoSvg)
  const DIRECTION_VIEWS = { a: Viewfinder, b: ControlRoom, c: RecordingLight }
  const Main = $derived(DIRECTION_VIEWS[direction])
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
      <Main {snap} {error} {act} {steps} {onRestart} />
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

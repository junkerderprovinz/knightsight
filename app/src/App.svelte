<script lang="ts">
  import { onMount } from 'svelte'
  import { connect } from './lib/backend'
  import { idleSnapshot, type Backend, type Snapshot } from './lib/backend/types'
  import { nextSteps, type Step } from './lib/steps'
  import PinboardView from './pinboard/PinboardView.svelte'
  import Shell from './Shell.svelte'

  let { view }: { view: 'panel' | 'bar' } = $props()

  const web = import.meta.env.MODE === 'web'
  // macOS keeps its own title bar, and the browser preview draws the bar to
  // show the window the way Windows and Linux get it.
  const frame = web || !navigator.userAgent.includes('Mac')

  let backend = $state<Backend | null>(null)
  let snap = $state<Snapshot | null>(null)
  let steps = $state<Step[]>([])
  let unreachable = $state(false)
  const error = $derived(snap?.error ?? (unreachable ? 'unreachable' : null))

  function act(call: (b: Backend) => Promise<unknown>): void {
    if (!backend) return
    call(backend).then(
      () => (unreachable = false),
      () => (unreachable = true),
    )
  }

  onMount(() => {
    let stop: (() => void) | undefined
    connect(__APP_VERSION__)
      .then(async (connected) => {
        backend = connected
        stop = connected.watch((next) => {
          steps = nextSteps(steps, snap, next)
          snap = next
        })
        snap = await connected.load()
      })
      .catch(() => {
        snap ??= idleSnapshot(__APP_VERSION__)
        unreachable = true
      })
    return () => stop?.()
  })
</script>

{#if snap}
  {#if view === 'bar'}
    <PinboardView {snap} {act} />
  {:else if web}
    {#await import('./preview/Preview.svelte') then { default: Preview }}
      <Preview {snap} {error} {backend} {act} {steps} />
    {/await}
  {:else}
    <Shell {snap} {error} {backend} {act} {frame} {steps} />
  {/if}
{/if}

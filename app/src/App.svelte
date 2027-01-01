<script lang="ts">
  import { onMount } from 'svelte'
  import { connect } from './lib/backend'
  import { watchSystemAccent } from './lib/accent'
  import { idleSnapshot, type Backend, type Snapshot } from './lib/backend/types'
  import { lang, pickedLang } from './lib/locale.svelte'
  import { carryOverName } from './lib/name.svelte'
  import NoteCard from './pinboard/NoteCard.svelte'
  import PinboardView from './pinboard/PinboardView.svelte'
  import { BAR, CARD, watchShape } from './pinboard/shape'
  import Shell from './Shell.svelte'
  import { drawsTitleBar, type View } from './lib/view'

  let { view }: { view: View } = $props()

  const web = import.meta.env.MODE === 'web'
  // The browser preview draws the bar to show the window the way Windows and
  // most of Linux get it.
  const frame = web || drawsTitleBar(location.search, navigator.userAgent)

  let backend = $state<Backend | null>(null)
  let snap = $state<Snapshot | null>(null)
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
        watchSystemAccent(() => connected.systemAccent())
        stop = connected.watch((next) => (snap = next))
        snap = await connected.load()
        void carryOverName(() => connected.legacyName()).catch(() => {})
      })
      .catch(() => {
        snap ??= idleSnapshot(__APP_VERSION__)
        unreachable = true
      })
    return () => stop?.()
  })

  $effect(() => {
    const spoken = lang()
    if (view === 'panel' && backend && pickedLang()) void backend.setLanguage(spoken).catch(() => {})
  })

  $effect(() => {
    const root = document.getElementById('app')
    if (view === 'panel' || !backend || !root) return
    const to = backend
    if (view === 'bar') return watchShape(root, BAR, (solids, held) => void to.setBarShape(solids, held).catch(() => {}))
    return watchShape(root, CARD, (solids, held) => void to.setCardShape(solids, held).catch(() => {}))
  })
</script>

{#if snap}
  {#if view === 'bar'}
    <PinboardView {snap} {act} />
  {:else if view === 'card'}
    <NoteCard {snap} {act} />
  {:else if web}
    {#await import('./preview/Preview.svelte') then { default: Preview }}
      <Preview {snap} {error} {backend} {act} />
    {/await}
  {:else}
    <Shell {snap} {error} {backend} {act} {frame} />
  {/if}
{/if}

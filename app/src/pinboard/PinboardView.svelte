<script lang="ts">
  import { untrack } from 'svelte'
  import type { Backend, Snapshot, Tool } from '../lib/backend/types'
  import { plural } from '../lib/i18n'
  import { lang, t } from '../lib/locale.svelte'
  import { TOOLS } from './kinds'
  import NoteList from './NoteList.svelte'
  import PinboardBar from './PinboardBar.svelte'
  import Toasts, { type Toast } from './Toasts.svelte'

  let { snap, act }: { snap: Snapshot; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  const board = $derived(snap.pinboard)
  let toasts: Toast[] = $state([])
  let nextToast = 0

  function toast(text: string, ...actions: Toast['actions']): void {
    toasts.push({ id: nextToast++, text, actions })
  }

  function send(): void {
    if (board.notes.length === 0) toast(t('list.empty'))
    else act((b) => b.sendNotes())
  }

  function approve(): void {
    if (board.notes.length === 0) {
      act((b) => b.approve(false))
      return
    }
    toast(
      plural(lang(), 'approve.question', board.notes.length),
      { label: t('approve.along'), run: () => act((b) => b.approve(true)) },
      { label: t('approve.only'), run: () => act((b) => b.approve(false)) },
    )
  }

  function keys(event: KeyboardEvent): void {
    if (!board.open || event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return
    if (event.target instanceof Element && event.target.closest('input, textarea, select, [contenteditable]')) return
    const tool = event.key === 'Escape' ? board.tool : TOOLS.find((known) => known.key === event.key.toUpperCase())?.id
    if (!tool) return
    event.preventDefault()
    act((b) => b.setTool(tool))
  }

  interface Seen {
    tool: Tool | null
    notes: number[]
  }
  let seen: Seen | null = null

  // Says what just changed, whether it changed here, on the share or by a key.
  function tell(now: Seen | null): void {
    const before = seen
    seen = now
    if (!now) {
      toasts = []
      return
    }
    const added = before && now.notes.find((id) => !before.notes.includes(id))
    const gone = before?.notes.filter((id) => !now.notes.includes(id)) ?? []
    if (added) toast(t('note.saved', { number: added }))
    else if (gone.length === 1) toast(t('note.deleted', { number: gone[0]! }))
    else if (now.tool !== (before?.tool ?? null)) toast(t(now.tool ? `pinboard.${now.tool}Hint` : 'pinboard.off'))
  }

  $effect(() => {
    const now = board.open ? { tool: board.tool, notes: board.notes.map((note) => note.id) } : null
    untrack(() => tell(now))
  })
</script>

<svelte:window onkeydown={keys} />

{#if board.open}
  <div class={["pinboard", { "is-low": board.low }]}>
    <PinboardBar {board} {act} onSend={send} onApprove={approve} />
    <div class={["pb-room", { below: !board.low }]}>
      {#if board.listOpen}
        <NoteList {board} title={snap.target?.title ?? ''} {act} {toast} onSend={send} onApprove={approve} />
      {/if}
      <Toasts {toasts} onDone={(id) => (toasts = toasts.filter((toast) => toast.id !== id))} />
    </div>
  </div>
{/if}

<style>
  .pinboard {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    box-sizing: border-box;
    width: 100%;
    padding: 16px;
  }

  .pinboard.is-low {
    flex-direction: column-reverse;
  }

  :global(html[data-view='bar']) .pinboard {
    height: 100vh;
  }
</style>

<script lang="ts">
  import type { Backend, Note } from '../lib/backend/types'
  import { dragHandle } from '../lib/drag'
  import { keyChord } from '../lib/i18n'
  import { ON_MAC } from '../lib/keys'
  import { lang, t } from '../lib/locale.svelte'
  import { savedName } from '../lib/name.svelte'
  import { placed, spotLines } from '../lib/status'
  import Info from './Info.svelte'
  import { KINDS } from './kinds'
  import './pinboard.css'
  import SureButton from './SureButton.svelte'

  let { note, title, saved, act }: { note: Note; title: string; saved: boolean; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  // svelte-ignore state_referenced_locally
  let text = $state(note.text)
  const canSave = $derived(text.trim() !== '')
  const canTakeBack = $derived(note.kind === 'drawing' && (note.strokes ?? 0) > 1)
  const how = $derived(t(note.kind === 'drawing' ? 'note.drawingHow' : 'note.how', { save: keyChord(lang(), [ON_MAC ? 'cmd' : 'ctrl', 'enter']), undo: keyChord(lang(), [ON_MAC ? 'cmd' : 'ctrl', 'z']) }))

  function save(): void {
    act((b) => b.saveNote(note.id, text.trim(), note.author || savedName.value.trim()))
  }

  function takeBack(): void {
    act((b) => b.undoStroke(note.id))
  }

  function keys(node: HTMLElement): () => void {
    const down = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return
      const chord = (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey
      // An empty note has no text to take back, so the shortcut takes back the
      // last stroke instead.
      if (chord && event.key.toLowerCase() === 'z' && event.target instanceof HTMLTextAreaElement && text === '' && canTakeBack) takeBack()
      else if (chord && event.key === 'Enter') {
        if (canSave) save()
      } else if (event.key === 'Escape') act((b) => b.dropNote())
      else return
      event.preventDefault()
    }
    node.addEventListener('keydown', down)
    return () => node.removeEventListener('keydown', down)
  }

  // A card opens for a mark just made or a note just picked, so what is typed next is its text.
  function takeKeys(field: HTMLElement): void {
    field.focus()
  }
</script>

<div id="pb-pop" {@attach keys}>
  <div class="pb-head" title={t('note.dragTip')} {@attach dragHandle(() => act((b) => b.startDrag()))}>
    <span class={["pb-badge", KINDS[note.kind].look]}>{@html KINDS[note.kind].glyph}{saved ? t('note.title', { number: note.id }) : t(`note.new.${note.kind}`)}</span>
    <span class="pb-sub">{title}</span>
  </div>
  <div class="pb-status"><span class="glim-num">{placed(lang(), note)}</span><Info text={how} /></div>
  <ul class="pb-spots">
    {#each spotLines(lang(), note) as line, i (i)}<li>{line}</li>{/each}
  </ul>
  <textarea {@attach takeKeys} aria-label={t('note.placeholder')} placeholder={t('note.placeholder')} bind:value={text}></textarea>
  <div class="pb-foot">
    {#if saved}
      <SureButton class="quiet" label={t('note.delete')} sure={t('note.sure')} onConfirm={() => act((b) => b.deleteNote(note.id))} />
    {/if}
    {#if note.kind === 'drawing'}
      <button class="quiet" disabled={!canTakeBack} onclick={takeBack}>{t('note.strokeBack')}</button>
    {/if}
    <button onclick={() => act((b) => b.dropNote())}>{t('note.cancel')}</button>
    <button class="main" disabled={!canSave} onclick={save}>{t('note.save')}</button>
  </div>
</div>

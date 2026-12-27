<script lang="ts">
  import { Button, Card, ConfirmButton, IconButton, TextArea, TextField } from '@glimstone/svelte'
  import type { Backend, Note } from '../lib/backend/types'
  import { glyphForKey } from '../lib/icons'
  import { t, words } from '../lib/locale.svelte'
  import { savedName } from '../lib/name.svelte'

  let { note, number, act }: { note: Note; number: number | null; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  // svelte-ignore state_referenced_locally
  let text = $state(note.text)
  // svelte-ignore state_referenced_locally
  let author = $state(note.author || savedName.value)
  const title = $derived(number === null ? t('note.new') : t('note.title', { number }))
  const canSave = $derived(text.trim() !== '')
  const canTakeBack = $derived(note.kind === 'drawing' && (note.strokes ?? 0) > 1)

  function save(): void {
    act((b) => b.saveNote(note.id, text.trim(), author.trim()))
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

<div class="editor" {@attach keys}>
  <Card {title} hint={t('note.moreSpots')}>
    {#snippet action()}
      <IconButton tip={t('window.close')} glyph={glyphForKey('common.close')!} onclick={() => act((b) => b.dropNote())} />
    {/snippet}
    <div class="editor-fields">
      <TextArea {@attach takeKeys} aria-label={t('note.placeholder')} placeholder={t('note.placeholder')} rows={4} bind:value={text} />
      <TextField label={t('note.author')} width="medium" bind:value={author} />
    </div>
    <div class="editor-foot">
      <span class="editor-delete">
        <ConfirmButton label={t('note.delete')} labelKey="note.delete" verb="delete" compact text={words().confirmButton} onConfirm={() => act((b) => b.deleteNote(note.id))} />
      </span>
      {#if note.kind === 'drawing'}
        <Button label={t('note.strokeBack')} labelKey="note.strokeBack" disabled={!canTakeBack} onClick={takeBack} />
      {/if}
      <Button label={t('note.save')} labelKey="note.save" tone="accent" disabled={!canSave} onClick={save} />
    </div>
  </Card>
</div>

<style>
  .editor {
    width: min(100%, 29rem);
  }

  .editor-fields {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .editor-foot {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-2);
    margin-top: var(--space-4);
  }

  .editor-delete {
    margin-inline-end: auto;
  }
</style>

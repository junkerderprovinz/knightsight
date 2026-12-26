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
</script>

<div class="editor">
  <Card {title} hint={t('note.moreSpots')}>
    {#snippet action()}
      <IconButton tip={t('window.close')} glyph={glyphForKey('common.close')!} onclick={() => act((b) => b.dropNote())} />
    {/snippet}
    <div class="editor-fields">
      <TextArea aria-label={t('note.placeholder')} placeholder={t('note.placeholder')} rows={4} bind:value={text} />
      <TextField label={t('note.author')} width="medium" bind:value={author} />
    </div>
    <div class="editor-foot">
      <span class="editor-delete">
        <ConfirmButton label={t('note.delete')} labelKey="note.delete" verb="delete" compact text={words().confirmButton} onConfirm={() => act((b) => b.deleteNote(note.id))} />
      </span>
      {#if note.kind === 'drawing'}
        <Button label={t('note.strokeBack')} labelKey="note.strokeBack" disabled={(note.strokes ?? 0) <= 1} onClick={() => act((b) => b.undoStroke(note.id))} />
      {/if}
      <Button label={t('note.save')} labelKey="note.save" tone="accent" disabled={text.trim() === ''} onClick={() => act((b) => b.saveNote(note.id, text.trim(), author.trim()))} />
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

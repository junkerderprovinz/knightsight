<script lang="ts">
  import { Button, Card, EmptyState, IconButton, ListRow } from '@glimstone/svelte'
  import type { Backend, Note } from '../lib/backend/types'
  import { glyphForKey } from '../lib/icons'
  import { lang, t } from '../lib/locale.svelte'
  import { spotText } from '../lib/status'

  let { notes, act }: { notes: Note[]; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  function meta(note: Note): string {
    const spot = spotText(lang(), note)
    return note.author ? `${spot}, ${t('note.from', { author: note.author })}` : spot
  }
</script>

<div class="list">
  <Card title={t('list.title')} hint={t('pinboard.empty')}>
    {#snippet action()}
      <IconButton tip={t('list.close')} glyph={glyphForKey('list.close')!} onclick={() => act((b) => b.toggleNoteList())} />
    {/snippet}
    {#if notes.length === 0}
      <EmptyState nested title={t('list.empty')} />
    {:else}
      <div class="list-rows">
        {#each notes as note, i (note.id)}
          <ListRow
            name={`${t('note.title', { number: i + 1 })}: ${note.text}`}
            meta={meta(note)}
            action={{ label: t('note.goThere'), labelKey: 'note.goThere', onClick: () => act((b) => b.goToNote(note.id)) }}
          />
        {/each}
      </div>
    {/if}
    <div class="list-foot">
      <Button label={t('list.saveFile')} labelKey="list.saveFile" disabled={notes.length === 0} onClick={() => act((b) => b.saveNotesFile())} />
      <Button label={t('pinboard.send')} labelKey="pinboard.send" tone="accent" disabled={notes.length === 0} onClick={() => act((b) => b.sendNotes())} />
    </div>
  </Card>
</div>

<style>
  .list {
    flex: 0 1 26rem;
  }

  .list-rows {
    display: flex;
    flex-direction: column;
    max-height: 15rem;
    overflow-y: auto;
  }

  .list-foot {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    margin-top: var(--space-4);
  }
</style>

<script lang="ts">
  import type { Backend, Pinboard } from '../lib/backend/types'
  import { lang, t } from '../lib/locale.svelte'
  import { savedName, setName } from '../lib/name.svelte'
  import { notesText, spotLines } from '../lib/status'
  import { GLYPHS } from './glyphs'
  import Info from './Info.svelte'
  import { KINDS } from './kinds'
  import SureButton from './SureButton.svelte'

  interface Props {
    board: Pinboard
    title: string
    act: (call: (b: Backend) => Promise<unknown>) => void
    toast: (text: string) => void
    onSend: () => void
    onApprove: () => void
  }

  let { board, title, act, toast, onSend, onApprove }: Props = $props()

  function copy(): void {
    navigator.clipboard.writeText(notesText(lang(), title, board.notes)).then(
      () => toast(t('list.copied')),
      () => toast(t('list.copyFailed')),
    )
  }

  function clear(): void {
    for (const note of board.notes) act((b) => b.deleteNote(note.id))
  }
</script>

<aside id="pb-panel" aria-label={t('pinboard.notes')}>
  <header>
    <span class="pb-badge">{@html GLYPHS.list}{t('pinboard.notes')} <span class="glim-num">{board.notes.length}</span></span>
    <Info text={t('list.how')} />
    <button class="pb-icon" aria-label={t('list.close')} title={t('list.close')} onclick={() => act((b) => b.toggleNoteList())}>{@html GLYPHS.close}</button>
  </header>
  <div class="pb-list">
    <div class="pb-rows">
      <label class="pb-row"><span>{t('note.author')}</span><input value={savedName.value} placeholder={t('list.who')} oninput={(event) => setName(event.currentTarget.value)} /></label>
      <label class="pb-row">
        <span>{t('list.show')}</span>
        <button role="switch" aria-checked={!board.marksHidden} aria-label={t('list.show')} class={["pb-switch", { on: !board.marksHidden }]} onclick={() => act((b) => b.toggleMarks())}></button>
      </label>
    </div>
    {#if board.notes.length === 0}
      <div class="pb-empty">{@html GLYPHS.pin}<b>{t('list.empty')}</b><span>{t('pinboard.empty')}</span></div>
    {:else}
      <div class="pb-group">
        <div class="pb-cap"><span class="pb-badge"><span class="pb-title">{title}</span></span></div>
        {#each board.notes as note (note.id)}
          <div class="pb-item">
            <span class={["pb-pin", KINDS[note.kind].look]}>{note.id}</span>
            <div class="pb-grow">
              {#each spotLines(lang(), note) as line, i (i)}<div class="pb-where">{line}</div>{/each}
              <div class="pb-text">{note.text}</div>
            </div>
            <div class="pb-act">
              <button onclick={() => act((b) => b.goToNote(note.id))}>{t('note.goThere')}</button>
              <SureButton bare label={t('list.delete', { number: note.id })} sure={t('note.sure')} onConfirm={() => act((b) => b.deleteNote(note.id))} />
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
  <footer>
    {#if board.notes.length > 0}
      <SureButton bare data-do="clear" label={t('list.clear')} sure={t('list.clearSure')} onConfirm={clear} />
    {/if}
    <button onclick={copy}>{@html GLYPHS.copy}{t('list.copy')}</button>
    <button onclick={() => (board.notes.length === 0 ? toast(t('list.empty')) : act((b) => b.saveNotesFile()))}>{@html GLYPHS.download}{t('list.saveFile')}</button>
    <button title={t('pinboard.allGoodTip')} onclick={onApprove}>{@html GLYPHS.done}{t('pinboard.allGood')}</button>
    <button class="main" title={t('pinboard.sendTip')} onclick={onSend}>{@html GLYPHS.send}{t('pinboard.send')}</button>
  </footer>
</aside>

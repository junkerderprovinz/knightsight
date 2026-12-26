<script lang="ts">
  import { Selector, TextArea } from '@glimstone/svelte'
  import * as G from '../lib/glyphs'
  import { glyph } from '../lib/icons'
  import type { Direction } from '../lib/direction'

  // The reviewer's pick and note per direction, plus the tray question. They live in
  // localStorage so a reload keeps them, and travel with the pinboard's Absenden.
  // A reworked direction gets a new key, so it starts without the answer to its
  // old look.
  let { direction }: { direction: Direction } = $props()

  type Pick = 'ja' | 'nein' | 'aendern'
  type Entry = { pick: Pick | null; note: string }
  const KEY = 'ks-ui-verdicts'
  const TOPICS = [
    { id: 'a', key: 'a-modes', title: 'Richtung A: Vorder- und Hintergrund' },
    { id: 'b', key: 'b', title: 'Richtung B: Leitstand' },
    { id: 'tray', key: 'tray', title: 'Symbol im Infobereich' },
  ] as const

  const load = (): Record<string, Entry> => {
    try {
      return JSON.parse(localStorage.getItem(KEY) ?? '{}')
    } catch {
      return {}
    }
  }
  const entries = $state<Record<string, Entry>>(load())
  for (const t of TOPICS) entries[t.key] ??= { pick: null, note: '' }

  $effect(() => localStorage.setItem(KEY, JSON.stringify(entries)))

  const LABEL: Record<Pick, string> = { ja: 'Ja', nein: 'Nein', aendern: 'Ändern' }
  const PICKS = [
    { id: 'ja' as const, label: LABEL.ja, glyph: glyph(G.IconConfirm) },
    { id: 'nein' as const, label: LABEL.nein, glyph: glyph(G.IconClose) },
    { id: 'aendern' as const, label: LABEL.aendern, glyph: glyph(G.IconPencil) },
  ]

  $effect(() => {
    ;(window as unknown as { PW_EXTRA: () => string }).PW_EXTRA = () =>
      TOPICS.map((t) => {
        const e = entries[t.key]!
        const note = e.note.trim()
        return `- ${t.title}: ${e.pick ? LABEL[e.pick] : 'offen'}${note ? ` (${note})` : ''}`
      }).join('\n')
  })

  const shown = $derived(TOPICS.filter((t) => t.id === direction || t.id === 'tray'))
</script>

<div class="verdicts">
  {#each shown as topic (topic.id)}
    <section class="verdict">
      <h3 class="verdict-title">{topic.title}</h3>
      {#if topic.id === 'tray'}
        <p class="verdict-text">
          KnightSight 1.x hatte kein Symbol unten rechts. Die neue Version legt eins an: Zeigen, Freigabe beenden, Beenden. Das X
          schließt dann nur das Fenster, KnightSight läuft weiter. Soll das so bleiben?
        </p>
      {/if}
      <Selector items={PICKS} bind:value={entries[topic.key]!.pick} label={topic.title} labels="textGlyph" inline />
      <TextArea bind:value={entries[topic.key]!.note} label="Notiz" rows={2} width="fill" />
    </section>
  {/each}
</div>

<style>
  .verdicts {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  .verdict {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .verdict-title {
    margin: 0;
    font-size: var(--text-meta);
    font-weight: var(--font-weight-strong);
    color: var(--stone-text-sub);
  }

  .verdict-text {
    margin: 0;
    max-width: 60ch;
    color: var(--stone-text);
  }
</style>

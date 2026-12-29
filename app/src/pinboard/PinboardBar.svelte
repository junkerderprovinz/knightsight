<script lang="ts">
  import { PEN_MAX, PEN_MIN, type Backend, type Pinboard } from '../lib/backend/types'
  import { dragHandle } from '../lib/drag'
  import { t } from '../lib/locale.svelte'
  import { COLOURS, colourName } from './colours'
  import { GLYPHS } from './glyphs'
  import { TOOLS } from './kinds'
  import './pinboard.css'

  let { board, act, onSend, onApprove }: { board: Pinboard; act: (call: (b: Backend) => Promise<unknown>) => void; onSend: () => void; onApprove: () => void } = $props()

  const FOLDED = 'knightsight-bar-folded'

  let bar: HTMLElement
  let folded = $state(globalThis.localStorage?.getItem(FOLDED) === '1')
  let choosing = $state(false)
  let dragged = false
  const colour = $derived(colourName(board.colour))
  const fill = $derived(`${((board.penWidth - PEN_MIN) / (PEN_MAX - PEN_MIN)) * 100}%`)

  function fold(): void {
    if (dragged) return
    folded = !folded
    localStorage.setItem(FOLDED, folded ? '1' : '0')
    choosing = false
    if (folded && board.listOpen) act((b) => b.toggleNoteList())
  }

  function gripKeys(event: KeyboardEvent): void {
    if (event.key !== 'Enter' && event.key !== ' ') return
    event.preventDefault()
    fold()
  }

  function putBack(event: MouseEvent): void {
    if (event.target instanceof Element && event.target.closest('button, .pb-colours, .pb-widths')) return
    act((b) => b.resetBar())
  }

  function choose(kept: string): void {
    act((b) => b.setBarColour(kept))
    choosing = false
  }

  function takeKeys(menu: HTMLElement): void {
    menu.querySelector<HTMLElement>('[aria-checked="true"]')?.focus()
  }
</script>

<svelte:window
  onpointerdowncapture={(event) => {
    if (event.target instanceof Node && !bar.contains(event.target)) choosing = false
  }}
  onkeydowncapture={(event) => {
    if (event.key !== 'Escape' || !choosing) return
    event.stopImmediatePropagation()
    choosing = false
  }}
/>

<div
  id="pb-bar"
  bind:this={bar}
  class={{ tinted: colour !== 'grey', folded }}
  data-colour={colour}
  role="toolbar"
  tabindex="-1"
  aria-label={t('pinboard.bar')}
  onpointerdown={() => (dragged = false)}
  ondblclick={putBack}
  {@attach dragHandle(() => {
    dragged = true
    act((b) => b.startDrag())
  })}
>
  {#if folded}
    <span class={["grip", { on: board.tool }]} data-grip role="button" tabindex="0" aria-expanded="false" aria-label={t('pinboard.unfold')} title={t('pinboard.unfoldTip')} onclick={fold} onkeydown={gripKeys}>
      {@html GLYPHS.pin}<span class="pb-count glim-num">{board.notes.length}</span>
    </span>
  {:else}
    <span class="grip" data-grip role="button" tabindex="0" aria-expanded="true" aria-label={t('pinboard.fold')} title={t('pinboard.foldTip')} onclick={fold} onkeydown={gripKeys}></span>
    {#each TOOLS as tool (tool.id)}
      <span class="pb-pen">
        <button class={{ on: board.tool === tool.id }} aria-pressed={board.tool === tool.id} title={t(`pinboard.${tool.id}Tip`)} onclick={() => act((b) => b.setTool(tool.id))}>
          {@html tool.glyph}<span class="long">{t(`pinboard.${tool.id}`)}</span><kbd>{tool.key}</kbd>
        </button>
        {#if tool.id === 'pen' && board.tool === 'pen'}
          <div class={["pb-widths", { below: !board.low }]} role="group" aria-label={t('pinboard.penWidth')}>
            <svg class="pb-sample" viewBox="0 0 184 44" aria-hidden="true"><path d="M14 30C40 8 62 8 84 22s46 14 86-8" stroke-width={board.penWidth} /></svg>
            <label>
              <input
                type="range"
                min={PEN_MIN}
                max={PEN_MAX}
                step="1"
                value={board.penWidth}
                style:--pb-fill={fill}
                aria-label={t('pinboard.penWidth')}
                oninput={(event) => {
                  const width = event.currentTarget.valueAsNumber
                  act((b) => b.setPenWidth(width))
                }}
              /><output class="glim-num">{board.penWidth} px</output>
            </label>
          </div>
        {/if}
      </span>
    {/each}
    <button class={{ open: board.listOpen }} aria-expanded={board.listOpen} title={t('pinboard.notesTip')} onclick={() => act((b) => b.toggleNoteList())}>
      {@html GLYPHS.list}<span class="long">{t('pinboard.notes')}</span><span class="pb-count glim-num">{board.notes.length}</span>
    </button>
    <button title={t('pinboard.sendTip')} onclick={onSend}>{@html GLYPHS.send}<span class="long">{t('pinboard.send')}</span></button>
    <button title={t('pinboard.allGoodTip')} onclick={onApprove}>{@html GLYPHS.done}<span class="long">{t('pinboard.allGood')}</span></button>
    <button class={["pb-tint", { open: choosing }]} aria-label={t('pinboard.colour')} aria-expanded={choosing} title={t('pinboard.colour')} onclick={() => (choosing = !choosing)}>{@html GLYPHS.look}</button>
    <button class="pb-tint" aria-label={t('pinboard.close')} title={t('pinboard.close')} onclick={() => act((b) => b.togglePinboard())}>{@html GLYPHS.close}</button>
    {#if choosing}
      <div class={["pb-colours", { below: !board.low }]} role="radiogroup" aria-label={t('pinboard.colour')} {@attach takeKeys}>
        {#each COLOURS as { kept, name } (name)}
          <button data-colour={name} role="radio" aria-checked={name === colour} aria-label={t(`colour.${name}`)} title={t(`colour.${name}`)} onclick={() => choose(kept)}></button>
        {/each}
      </div>
    {/if}
  {/if}
</div>

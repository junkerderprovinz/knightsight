<script lang="ts">
  import { t } from '../lib/locale.svelte'
  import { GLYPHS } from './glyphs'

  // The first click asks, the second one deletes.
  let { label, sure, bare = false, onConfirm, ...rest }: { label: string; sure: string; bare?: boolean; onConfirm: () => void; class?: string; 'data-do'?: string } = $props()

  let asking = $state(false)
</script>

<button
  {...rest}
  class={[rest.class, { 'pb-icon': bare && !asking, 'pb-sure': asking }]}
  aria-label={bare && !asking ? label : undefined}
  title={bare && !asking ? t('note.delete') : undefined}
  onclick={() => (asking ? onConfirm() : (asking = true))}
  onblur={() => (asking = false)}
  onpointerleave={() => (asking = false)}
>
  {@html GLYPHS.trash}{asking ? sure : bare ? '' : label}
</button>

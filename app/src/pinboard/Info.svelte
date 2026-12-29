<script lang="ts">
  import { GLYPHS } from './glyphs'

  let { text }: { text: string } = $props()
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<span class="pb-info" tabindex="0" role="img" aria-label={text}>{@html GLYPHS.info}<span class="pb-tip">{text}</span></span>

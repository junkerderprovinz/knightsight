<script lang="ts">
  import { IconClose, IconTipButton, IconWindowMaximise, IconWindowMinimise, IconWindowRestore } from '@glimstone/svelte'

  // The window's own three buttons, at the end of the page head, so the panel has a single
  // row on top instead of a title bar over the head.
  let {
    maximised,
    text,
    onMinimise,
    onToggleMaximise,
    onClose,
  }: {
    maximised: boolean
    text: { minimise: string; maximise: string; restore: string; close: string }
    onMinimise: () => void
    onToggleMaximise: () => void
    onClose: () => void
  } = $props()
</script>

<div class="window-buttons">
  <IconTipButton tip={text.minimise} onclick={onMinimise} class="glim-window-button">
    <span class="glim-window-square">{@render IconWindowMinimise()}</span>
  </IconTipButton>
  <IconTipButton tip={maximised ? text.restore : text.maximise} onclick={onToggleMaximise} class="glim-window-button">
    <span class="glim-window-square">{#if maximised}{@render IconWindowRestore()}{:else}{@render IconWindowMaximise()}{/if}</span>
  </IconTipButton>
  <IconTipButton tip={text.close} onclick={onClose} class="glim-window-button">
    <span class="glim-window-square">{@render IconClose()}</span>
  </IconTipButton>
</div>

<style>
  .window-buttons {
    display: flex;
    flex: none;
    align-items: center;
  }

  .window-buttons :global(.glim-window-button) {
    width: 2.5rem;
    height: 3rem;
  }
</style>

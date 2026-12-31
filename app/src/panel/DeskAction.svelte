<script lang="ts">
  import { Button, ConfirmButton } from '@glimstone/svelte'
  import { deskAtRest, type Desk } from '../lib/backend/types'
  import { t, words } from '../lib/locale.svelte'
  import type { Act } from './types'

  // What the own desk offers in its state. Removing a closed desk stays a quiet
  // glyph beside Open, so the row keeps one main action.
  let { desk, needsSetup, act }: { desk: Desk; needsSetup: boolean; act: Act } = $props()

  const shown = $derived(desk.state === 'open' && desk.shown)
  // In a narrow window the question only fits once Show gives up its words.
  let asking = $state(false)
</script>

<span class="desk-action">
  {#if desk.state === 'absent'}
    <Button label={t('desk.setUp')} labelKey="desk.setUp" tone="accent" title={t('desk.setUpTip')} onClick={() => act((b) => b.setUpDesk())} />
  {:else if desk.state === 'settingUp'}
    <Button label={t('desk.setUp')} labelKey="desk.setUp" busy disabled title={t('desk.setUpTip')} />
  {:else if deskAtRest(desk)}
    {#if needsSetup}
      <ConfirmButton label={t('desk.remove')} labelKey="desk.remove" verb="remove" compact text={words().confirmButton} onConfirm={() => act((b) => b.removeDesk())} />
    {/if}
    <Button label={t('desk.openButton')} labelKey="desk.openButton" tone="accent" onClick={() => act((b) => b.openDesk())} />
  {:else if desk.state === 'failed'}
    <Button label={t('desk.retry')} labelKey="desk.retry" tone="accent" title={t('desk.setUpTip')} onClick={() => act((b) => b.setUpDesk())} />
  {:else if desk.state === 'opening'}
    <Button label={t('desk.openButton')} labelKey="desk.openButton" tone="accent" busy disabled />
  {:else if desk.state === 'open'}
    <ConfirmButton
      label={t('desk.closeButton')}
      labelKey="desk.closeButton"
      question={t('desk.closeAsk')}
      title={t('desk.closeTip')}
      text={words().confirmButton}
      onArm={(armed) => (asking = armed)}
      onConfirm={() => act((b) => b.closeDesk())}
    />
    <Button
      label={t(shown ? 'desk.hide' : 'desk.show')}
      labelKey={shown ? 'desk.hide' : 'desk.show'}
      compactBelow={asking ? 760 : undefined}
      title={t(shown ? 'desk.hideTip' : 'desk.showTip')}
      onClick={() => act((b) => b.showDesk(!shown))}
    />
  {/if}
</span>

<style>
  .desk-action {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
  }
</style>

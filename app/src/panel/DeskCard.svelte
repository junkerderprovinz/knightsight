<script lang="ts">
  import { Button, Card, ConfirmButton, FieldRow, Notice, UnavailableNotice, useDismissed } from '@glimstone/svelte'
  import type { Backend, Desk } from '../lib/backend/types'
  import { lang, t, words } from '../lib/locale.svelte'
  import { deskView } from '../lib/status'

  let { desk, act }: { desk: Desk; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  const view = $derived(deskView(lang(), desk))
  const introClosed = useDismissed('knightsight-notice-desk-intro')
</script>

<Card title={t('desk.title')} hint={t('desk.hint')} hueIndex={1}>
  {#if desk.state === 'unsupported'}
    <UnavailableNotice title={t('desk.title')} reason={t('desk.unsupported')} />
  {:else}
    <div class="desk">
      {#if desk.state === 'absent' && !introClosed.current}
        <Notice tone="neutral" text={words().notice} onDismiss={() => (introClosed.current = true)}>{t('desk.intro')}</Notice>
      {/if}

      <FieldRow label={t('desk.status')} value={view.label} tone={view.tone} />

      {#if view.line}
        <Notice tone={desk.state === 'failed' ? 'fail' : 'warn'}>{view.line}</Notice>
      {/if}

      <div class="desk-actions">
        {#if desk.state === 'absent'}
          <Button label={t('desk.setUp')} labelKey="desk.setUp" tone="accent" title={t('desk.setUpTip')} onClick={() => act((b) => b.setUpDesk())} />
        {:else if desk.state === 'settingUp'}
          <Button label={t('desk.setUp')} labelKey="desk.setUp" busy disabled title={t('desk.setUpTip')} />
        {:else if desk.state === 'failed'}
          <Button label={t('desk.retry')} labelKey="desk.retry" tone="accent" title={t('desk.setUpTip')} onClick={() => act((b) => b.setUpDesk())} />
        {:else if desk.state === 'closed'}
          <ConfirmButton label={t('desk.remove')} labelKey="desk.remove" verb="remove" text={words().confirmButton} onConfirm={() => act((b) => b.removeDesk())} />
          <Button label={t('desk.openButton')} labelKey="desk.openButton" tone="accent" onClick={() => act((b) => b.openDesk())} />
        {:else if desk.state === 'opening'}
          <Button label={t('desk.openButton')} labelKey="desk.openButton" tone="accent" busy disabled />
        {:else if desk.state === 'open'}
          <ConfirmButton
            label={t('desk.closeButton')}
            labelKey="desk.closeButton"
            question={t('desk.closeAsk')}
            title={t('desk.closeTip')}
            text={words().confirmButton}
            onConfirm={() => act((b) => b.closeDesk())}
          />
        {/if}
      </div>
    </div>
  {/if}
</Card>

<style>
  .desk {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .desk-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-2);
  }
</style>

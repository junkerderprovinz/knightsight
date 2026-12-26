<script lang="ts">
  import { Button, Notice } from '@glimstone/svelte'
  import type { ErrorCode } from '../lib/backend/types'
  import { t, words } from '../lib/locale.svelte'
  import type { Act } from './types'

  let { error, act, onRestart }: { error: ErrorCode | null; act: Act; onRestart?: () => void } = $props()

  const offline = $derived(error === 'unreachable')
</script>

{#snippet restart()}
  <Button label={t('error.restart')} labelKey="error.restart" onClick={onRestart} />
{/snippet}

{#if error}
  <Notice tone="fail" text={words().notice} action={offline && onRestart ? restart : undefined} onDismiss={offline ? undefined : () => act((b) => b.dismissError())}>
    {t(`error.${error}`)}
  </Notice>
{/if}

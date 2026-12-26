<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Card, FieldRow, Kbd, TextField } from '@glimstone/svelte'
  import { dismissedNoticeCount, restoreNotices, subscribeNotices } from '@glimstone/core'
  import { keyChord } from '../lib/i18n'
  import { PINBOARD_KEYS, STOP_KEYS } from '../lib/keys'
  import { lang, t, words } from '../lib/locale.svelte'
  import { savedName, setName } from '../lib/name.svelte'

  let closed = $state(dismissedNoticeCount())
  onMount(() => subscribeNotices(() => (closed = dismissedNoticeCount())))

  const pinboardKeys = $derived(keyChord(lang(), PINBOARD_KEYS))
  const stopKeys = $derived(keyChord(lang(), STOP_KEYS))
</script>

<Card title={t('settings.general')} hueIndex={0}>
  <div class="rows">
    <FieldRow label={t('general.name')} hint={t('general.nameHint')}>
      <TextField width="medium" value={savedName.value} oninput={(event) => setName(event.currentTarget.value)} />
    </FieldRow>
    <FieldRow label={t('general.notices')} hint={t('general.noticesHint')}>
      <Button
        label={words().notice.restore}
        labelKey="general.noticesBack"
        disabled={closed === 0}
        title={closed === 0 ? t('general.noticesNone') : undefined}
        onClick={restoreNotices}
      />
    </FieldRow>
  </div>
</Card>

<Card title={t('general.shortcuts')} hueIndex={1}>
  <div class="rows">
    <FieldRow label={t('general.pinboardKey')} hint={t('general.pinboardKeyHint')}>
      <Kbd>{pinboardKeys}</Kbd>
    </FieldRow>
    <FieldRow label={t('general.stopKey')} hint={t('general.stopKeyHint')}>
      <Kbd>{stopKeys}</Kbd>
    </FieldRow>
  </div>
</Card>

<style>
  .rows {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
</style>

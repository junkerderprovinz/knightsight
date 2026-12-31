<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Card, FieldRow, Kbd, TextField, Toggle } from '@glimstone/svelte'
  import { dismissedNoticeCount, restoreNotices, subscribeNotices } from '@glimstone/core'
  import type { PanelWindow } from '../lib/backend/types'
  import { keyChord } from '../lib/i18n'
  import { ON_MAC, PINBOARD_KEYS, STOP_KEYS } from '../lib/keys'
  import { lang, t, words } from '../lib/locale.svelte'
  import { savedName, setName } from '../lib/name.svelte'
  import { drawsTitleBar } from '../lib/view'
  import type { Act } from '../panel/types'

  let { panel, act }: { panel: PanelWindow; act: Act } = $props()

  let closed = $state(dismissedNoticeCount())
  onMount(() => subscribeNotices(() => (closed = dismissedNoticeCount())))

  const tray = $derived(t(ON_MAC ? 'general.trayMac' : 'general.tray'))
  const ownTitleBar = drawsTitleBar(location.search, navigator.userAgent)
  const refused = $derived(panel.tray ? {} : { refused: t('general.noTray') })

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

<Card title={t('general.window')} hueIndex={1}>
  <div class="rows">
    <FieldRow label={t('general.closeToTray', { tray })} hint={t('general.closeToTrayHint')}>
      <Toggle checked={panel.tray && panel.closeToTray} {...refused} onChange={(on) => act((b) => b.setCloseToTray(on))} />
    </FieldRow>
    <!-- A title bar the system draws minimises without telling the app. -->
    {#if ownTitleBar}
      <FieldRow label={t('general.minimiseToTray', { tray })} hint={t('general.minimiseToTrayHint')}>
        <Toggle checked={panel.tray && panel.minimiseToTray} {...refused} onChange={(on) => act((b) => b.setMinimiseToTray(on))} />
      </FieldRow>
    {/if}
  </div>
</Card>

<Card title={t('general.shortcuts')} hueIndex={2}>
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

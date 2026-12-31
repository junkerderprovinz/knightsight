<script lang="ts">
  import { Selector, type SelectorItem } from '@glimstone/svelte'
  import type { Backend, PanelWindow } from '../lib/backend/types'
  import { glyphForKey } from '../lib/icons'
  import { t } from '../lib/locale.svelte'
  import GeneralTab from './GeneralTab.svelte'
  import InfoTab from './InfoTab.svelte'
  import LookTab from './LookTab.svelte'

  let {
    version,
    panel,
    backend,
    act,
  }: { version: string; panel: PanelWindow; backend: Backend | null; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  type Tab = 'general' | 'look' | 'info'
  const TABS: Tab[] = ['general', 'look', 'info']
  let tab = $state<Tab>('general')
  let direction = $state(1)

  const items: SelectorItem<Tab>[] = $derived(
    TABS.map((id) => {
      const key = `settings.${id}` as const
      const glyph = glyphForKey(key)
      return { id, label: t(key), ...(glyph ? { glyph } : {}) }
    }),
  )

  function choose(next: Tab): void {
    direction = TABS.indexOf(next) > TABS.indexOf(tab) ? 1 : -1
    tab = next
  }
</script>

<div class="settings">
  <Selector {items} value={tab} label={t('settings.tabs')} onChange={choose} equalWidth />
  {#key tab}
    <div class="settings-cards glim-tab-slide" style:--tab-dir={direction}>
      {#if tab === 'general'}
        <GeneralTab {panel} {act} />
      {:else if tab === 'look'}
        <LookTab />
      {:else}
        <InfoTab {version} {backend} {act} />
      {/if}
    </div>
  {/key}
</div>

<style>
  .settings {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .settings-cards {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }
</style>

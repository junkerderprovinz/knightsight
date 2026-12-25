<script lang="ts">
  import { CoffeeDialog, InfoAboutCard, InfoComponentsCard, InfoHelpCard, InfoVersionCard, type ComponentRow, type UpdateState } from '@glimstone/svelte'
  import { COFFEE_BUTTON_SVG } from '@glimstone/core/appMarks'
  import type { Backend } from '../lib/backend/types'
  import { githubGlyph, rawSnippet } from '../lib/icons'
  import { t, words } from '../lib/locale.svelte'

  let { version, backend, act }: { version: string; backend: Backend | null; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  const REPO = 'https://github.com/junkerderprovinz/knightsight'
  const COFFEE_WIDGET = 'https://buymeacoffee.com/widget/page/junkerderprovinz?description=&color=%23FFDD00'
  const coffeeArt = rawSnippet(COFFEE_BUTTON_SVG)
  const openUrl = (url: string) => act((b) => b.openUrl(url))

  let update = $state<UpdateState>({ kind: 'unchecked' })
  let autoUpdate = $state(true)
  let coffeeOpen = $state(false)

  async function check(): Promise<void> {
    if (!backend) return
    update = { kind: 'checking' }
    try {
      const newer = await backend.checkForUpdate()
      update = newer ? { kind: 'available', version: newer } : { kind: 'current', checkedAt: new Date() }
    } catch {
      update = { kind: 'failed' }
    }
  }

  const rows: ComponentRow[] = $derived([
    { name: 'KnightSight', kind: 'part', version, repoUrl: REPO, hint: t('info.partCore') },
    { name: 'KnightSight MCP', kind: 'part', version, repoUrl: REPO, hint: t('info.partMcp') },
  ])
</script>

<InfoVersionCard
  text={words().versionCard}
  name="KnightSight"
  {version}
  repoUrl={REPO}
  route="install"
  state={update}
  onCheck={() => void check()}
  onWhatsNew={() => openUrl(`${REPO}/releases`)}
  bind:autoUpdate
  {openUrl}
  hueIndex={0}
/>
<InfoComponentsCard text={words().componentsCard} name="KnightSight" {rows} {openUrl} hueIndex={1} />
<InfoHelpCard
  text={{ report: t('info.report'), repoButton: t('info.repo'), mailButton: '', mailSubject: '' }}
  repoUrl={`${REPO}/issues`}
  repoGlyph={githubGlyph}
  {openUrl}
  hueIndex={2}
/>
<InfoAboutCard
  text={{ title: t('info.aboutTitle'), body: t('info.about'), coffee: t('info.coffee'), coffeeButton: t('info.coffeeButton') }}
  onCoffee={() => (coffeeOpen = true)}
  {coffeeArt}
  hueIndex={3}
/>

{#if coffeeOpen}
  <CoffeeDialog
    widgetUrl={COFFEE_WIDGET}
    text={{ title: t('info.coffeeButton'), appeal: t('info.coffeeAppeal'), intro: t('info.coffeeIntro'), closeLabel: t('window.close') }}
    onClose={() => (coffeeOpen = false)}
  />
{/if}

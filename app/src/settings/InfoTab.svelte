<script lang="ts">
  import { InfoComponentsCard, InfoHelpCard, InfoVersionCard, type ComponentRow, type UpdateState } from '@glimstone/svelte'
  import type { Backend } from '../lib/backend/types'
  import { DISCORD, REPO } from '../lib/donate'
  import { discordGlyph, githubGlyph } from '../lib/icons'
  import { t, words } from '../lib/locale.svelte'
  import AboutCard from './AboutCard.svelte'

  let { version, backend, act }: { version: string; backend: Backend | null; act: (call: (b: Backend) => Promise<unknown>) => void } = $props()

  const openUrl = (url: string) => act((b) => b.openUrl(url))

  let update = $state<UpdateState>({ kind: 'unchecked' })
  let autoUpdate = $state(true)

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
<!-- The card draws the Discord button only while the sentence names Discord. -->
<InfoHelpCard
  text={{ title: t('info.help'), report: t('info.report'), repoButton: t('info.repo'), discordButton: t('info.discord'), mailButton: '', mailSubject: '' }}
  repoUrl={`${REPO}/issues`}
  repoGlyph={githubGlyph}
  discordUrl={DISCORD}
  {discordGlyph}
  {openUrl}
  hueIndex={2}
/>
<AboutCard {openUrl} hueIndex={3} />

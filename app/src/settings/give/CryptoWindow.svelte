<script lang="ts">
  import { COPIED_MS, copyText, type CryptoCoin as ShownCoin, type CryptoNetwork as ShownNetwork, type TileMark } from '@glimstone/core'
  import { CRYPTO_MARKS } from '@glimstone/core/cryptoMarks'
  import { CryptoDonateDialog } from '@glimstone/svelte'
  import { useWindowKeys } from '../../lib/dialog.svelte'
  import { CRYPTO_COINS, type CryptoNetwork } from '../../lib/donate'
  import { t } from '../../lib/locale.svelte'

  let { onClose }: { onClose: () => void } = $props()
  const card = useWindowKeys(() => onClose())

  const MARKS: Record<string, TileMark | undefined> = CRYPTO_MARKS

  const shown = (n: CryptoNetwork): ShownNetwork => ({ id: n.id, name: n.name, address: n.address, note: n.noteKey && t(n.noteKey) })

  // The coin's own colours light its tile up, so the lit tile matches its mark.
  const coins: ShownCoin[] = $derived(
    CRYPTO_COINS.map((c) => {
      const mark = MARKS[c.id]
      return { ...c, networks: c.networks.map(shown), tile: mark?.tile && mark.ink ? { color: mark.tile, ink: mark.ink } : undefined }
    }),
  )

  let coinId = $state(CRYPTO_COINS[0]!.id)
  let networkId = $state(CRYPTO_COINS[0]!.networks[0]!.id)
  let copied = $state(false)

  const coin = $derived(coins.find((c) => c.id === coinId) ?? coins[0]!)
  const network = $derived(coin.networks.find((n) => n.id === networkId) ?? coin.networks[0]!)

  $effect(() => {
    if (!copied) return
    const id = setTimeout(() => (copied = false), COPIED_MS)
    return () => clearTimeout(id)
  })
</script>

<CryptoDonateDialog
  {coins}
  {coin}
  {network}
  onPick={(nextCoin, nextNetwork) => {
    coinId = nextCoin.id
    networkId = nextNetwork.id
    copied = false
  }}
  text={{
    title: t('info.cryptoTitle'),
    appeal: t('info.donateAppealCrypto'),
    intro: t('info.cryptoIntro'),
    networks: t('info.cryptoNetworks'),
    copyLabel: copied ? t('info.copied') : t('info.copy'),
    closeLabel: t('window.close'),
  }}
  onCopy={(_, n) => void copyText(n.address).then((ok) => (copied = ok))}
  {onClose}
  bind:ref={card.el}
/>

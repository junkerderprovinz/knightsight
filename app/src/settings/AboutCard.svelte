<script lang="ts">
  import { InfoAboutCard } from '@glimstone/svelte'
  import { COFFEE_BUTTON_SVG } from '@glimstone/core/appMarks'
  import { insideTauri } from '../lib/backend'
  import { portal } from '../lib/dialog.svelte'
  import { PAYPAL } from '../lib/donate'
  import { bitcoinGlyph, paypalGlyph, rawSnippet } from '../lib/icons'
  import { t } from '../lib/locale.svelte'
  import CoffeeWindow from './give/CoffeeWindow.svelte'
  import CryptoWindow from './give/CryptoWindow.svelte'
  import PaypalWindow from './give/PaypalWindow.svelte'

  let { openUrl, hueIndex }: { openUrl: (url: string) => void; hueIndex: number } = $props()

  const coffeeArt = rawSnippet(COFFEE_BUTTON_SVG)
  let open = $state<'coffee' | 'paypal' | 'crypto' | null>(null)
  const close = () => (open = null)

  // The PayPal window's wallet button logs in through a popup that talks back
  // to the page. The shell lets it open on Windows, where the webview keeps the
  // two connected. The WebKit views on macOS and Linux open nothing, so there
  // PayPal's own donation page does the whole job.
  function paypal(): void {
    if (insideTauri() && !/Windows/.test(navigator.userAgent)) openUrl(PAYPAL)
    else open = 'paypal'
  }
</script>

<InfoAboutCard
  text={{
    title: t('info.aboutTitle'),
    body: t('info.about'),
    coffee: t('info.coffee'),
    coffeeButton: t('info.coffeeButton'),
    paypalButton: t('info.paypal'),
    cryptoButton: t('info.crypto'),
  }}
  onCoffee={() => (open = 'coffee')}
  {coffeeArt}
  onPaypal={paypal}
  {paypalGlyph}
  onCrypto={() => (open = 'crypto')}
  cryptoGlyph={bitcoinGlyph}
  {hueIndex}
/>

{#if open}
  <div style:display="contents" {@attach portal}>
    {#if open === 'coffee'}
      <CoffeeWindow onClose={close} />
    {:else if open === 'paypal'}
      <PaypalWindow onClose={close} />
    {:else}
      <CryptoWindow onClose={close} />
    {/if}
  </div>
{/if}

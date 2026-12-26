<script lang="ts">
  import { parseAmount, type GiveFrequency } from '@glimstone/core'
  import { PaypalDialog, Selector, usePaypalButtons, type PaypalSelectorProps } from '@glimstone/svelte'
  import { useWindowKeys } from '../../lib/dialog.svelte'
  import { PAYPAL_GIVING } from '../../lib/donate'
  import { t } from '../../lib/locale.svelte'

  let { onClose }: { onClose: () => void } = $props()
  const card = useWindowKeys(() => onClose())

  const AMOUNTS = ['10', '25', '50']
  // The id PaypalDialog gives the amount strip's label.
  const AMOUNT = 'paypal-amount'

  let frequency = $state<GiveFrequency>('once')
  let preset = $state('25')
  let typed = $state('')
  let status = $state<'idle' | 'done' | 'failed'>('idle')

  // Anything in the field replaces the presets, and an empty field hands the
  // amount back to them.
  const typing = $derived(typed.trim() !== '')
  const amount = $derived(typing ? parseAmount(typed) : preset)

  const buttonsRef = usePaypalButtons(() => ({
    config: PAYPAL_GIVING,
    frequency,
    amount,
    // What the donor's PayPal history calls the payment.
    description: 'KnightSight',
    onDone: () => (status = 'done'),
    onError: () => (status = 'failed'),
  }))
</script>

{#snippet selector({ labelledBy, options, value, onChange }: PaypalSelectorProps)}
  <!-- The amounts continue the palette where the frequencies end, so the two
       strips do not repeat each other's colours. -->
  <Selector
    items={options.map((o) => ({ id: o.value, label: o.label }))}
    {value}
    {onChange}
    label={labelledBy === AMOUNT ? t('info.paypalAmount') : t('info.paypalFrequency')}
    size="sm"
    hueOffset={labelledBy === AMOUNT ? 3 : 0}
  />
{/snippet}

<PaypalDialog
  text={{
    title: t('info.paypal'),
    appeal: t('info.donateAppeal'),
    intro: t('info.paypalIntro'),
    frequencyLabel: t('info.paypalFrequency'),
    frequencies: { once: t('info.paypalOnce'), month: t('info.paypalMonthly'), year: t('info.paypalYearly') },
    amountLabel: t('info.paypalAmount'),
    otherAmount: t('info.paypalOther'),
    loading: t('info.paypalLoading'),
    thanks: t('info.paypalThanks'),
    failed: t('info.paypalFailed'),
    closeLabel: t('window.close'),
  }}
  {frequency}
  onFrequency={(next) => {
    frequency = next
    status = 'idle'
  }}
  amounts={AMOUNTS}
  currencySymbol="€"
  preset={typing ? null : preset}
  onPreset={(next) => {
    preset = next
    typed = ''
  }}
  {typed}
  typedValid={typing && amount !== null}
  onTyped={(next) => (typed = next)}
  renderSelector={selector}
  {buttonsRef}
  {status}
  {onClose}
  bind:ref={card.el}
/>

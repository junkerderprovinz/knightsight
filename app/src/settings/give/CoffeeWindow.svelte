<script lang="ts">
  import { CoffeeDialog } from '@glimstone/svelte'
  import { useWindowKeys } from '../../lib/dialog.svelte'
  import { COFFEE_WIDGET } from '../../lib/donate'
  import { t } from '../../lib/locale.svelte'

  let { onClose }: { onClose: () => void } = $props()
  const card = useWindowKeys(() => onClose())
</script>

<CoffeeDialog
  widgetUrl={COFFEE_WIDGET}
  text={{ title: t('info.coffeeTitle'), appeal: t('info.donateAppeal'), intro: t('info.coffeeIntro'), closeLabel: t('window.close') }}
  {onClose}
  bind:ref={card.el}
/>

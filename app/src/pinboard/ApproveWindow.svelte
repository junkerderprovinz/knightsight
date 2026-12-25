<script lang="ts">
  import { Window } from '@glimstone/svelte'
  import { t } from '../lib/locale.svelte'

  // Asked only while notes are on the pinboard, since an approval with open
  // notes can mean either.
  let { onAnswer, onClose }: { onAnswer: (withNotes: boolean) => void; onClose: () => void } = $props()
</script>

<Window
  title={t('approve.title')}
  size="small"
  text={{ cancel: t('pick.cancel'), close: t('window.close') }}
  actions={[
    { label: t('approve.only'), labelKey: 'approve.only', onClick: () => onAnswer(false) },
    { label: t('approve.along'), labelKey: 'approve.along', primary: true, onClick: () => onAnswer(true) },
  ]}
  {onClose}
>
  <p class="approve">{t('approve.question')}</p>
</Window>

<style>
  .approve {
    margin: 0;
    text-wrap: pretty;
  }
</style>

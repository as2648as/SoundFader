<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import Dialog from './base/Dialog.svelte'

  interface Props {
    ontray: () => void
    onquit: () => void
    /** 沒有選擇就關掉說明，視窗維持開著。 */
    oncancel: () => void
  }

  let { ontray, onquit, oncancel }: Props = $props()
</script>

<Dialog title={t('trayNoticeTitle')} onclose={oncancel}>
  <p>{t('trayNotice')}</p>
  {#snippet actions()}
    <button type="button" onclick={onquit}>{t('quitInstead')}</button>
    <!-- svelte-ignore a11y_autofocus -->
    <button type="button" class="primary" autofocus onclick={ontray}>{t('understood')}</button>
  {/snippet}
</Dialog>

<style>
  p {
    margin: 0;
  }
</style>

<script lang="ts">
  import type { ComponentProps } from 'svelte'
  import App from './App.svelte'
  import Notice from './components/Notice.svelte'
  import { t } from './i18n/index.svelte.ts'
  import type { Panel } from './state/panel.svelte.ts'

  interface Props {
    panel: Panel
    controls: ComponentProps<typeof App>['controls']
  }

  let { panel, controls }: Props = $props()

  /** 設定頁還沒完成，按下時要說明，不能沒有反應。 */
  let notice = $state(false)

  /** 重新載入畫面。瀏覽器自己的快捷鍵在正式版全部關閉，只有這個由我們提供；核心不受影響。 */
  function onkeydown(event: KeyboardEvent) {
    if (!event.ctrlKey || event.shiftKey || event.altKey || event.metaKey || event.key.toLowerCase() !== 'r') return
    event.preventDefault()
    if (!event.repeat) location.reload()
  }
</script>

<svelte:window {onkeydown} />

<App {panel} {controls} onsettings={() => (notice = true)} />
{#if notice}<Notice text={t('settingsNotReady')} onclose={() => (notice = false)} />{/if}

<script lang="ts">
  import type { ComponentProps } from 'svelte'
  import App from './App.svelte'
  import TrayNotice from './components/TrayNotice.svelte'
  import type { Panel } from './state/panel.svelte.ts'
  import type { Scenery } from './state/scenery.svelte.ts'

  interface Props {
    panel: Panel
    scenery: Scenery
    controls: ComponentProps<typeof App>['controls'] & {
      /** 第一次關閉，要先說明會留在系統匣。 */
      closing: boolean
      leave: (how: 'tray' | 'quit') => void
    }
  }

  let { panel, scenery, controls = $bindable() }: Props = $props()

  /** 選過之後就不再說明。 */
  function answer(how: 'tray' | 'quit') {
    controls.closing = false
    panel.updateSettings({ trayNoticeShown: true, closeToTray: how === 'tray' })
    controls.leave(how)
  }

  /** 重新載入畫面。瀏覽器自己的快捷鍵在正式版全部關閉，只有這個由我們提供；核心不受影響。 */
  function onkeydown(event: KeyboardEvent) {
    if (!event.ctrlKey || event.shiftKey || event.altKey || event.metaKey || event.key.toLowerCase() !== 'r') return
    event.preventDefault()
    if (!event.repeat) void panel.flush().finally(() => location.reload())
  }
</script>

<svelte:window {onkeydown} />

<App {panel} {scenery} {controls} />
{#if controls.closing}
  <TrayNotice ontray={() => answer('tray')} onquit={() => answer('quit')} oncancel={() => (controls.closing = false)} />
{/if}

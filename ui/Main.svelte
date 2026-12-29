<script lang="ts">
  import { untrack, type ComponentProps } from 'svelte'
  import App from './App.svelte'
  import { dialogs } from './components/base/dialogs.svelte.ts'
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

  const ACTIVITY_MS = 30_000
  let reportedAt = -Infinity
  /** 重新啟動會打斷的事。 */
  const busy = $derived(panel.editor.active || dialogs.count > 0 || (panel.ready && panel.quiet))
  const ready = $derived(panel.ready)

  function reportActivity() {
    reportedAt = performance.now()
    panel.run('page.activity', { busy })
  }
  $effect(() => {
    void busy
    // 只在忙碌與否改變時回報；其他狀態改變不算使用者的操作
    if (ready) untrack(reportActivity)
  })

  /** 只看畫面、沒有送出操作時，核心也要知道有人在用，才不會自動重新啟動。 */
  function onactivity() {
    if (ready && performance.now() - reportedAt >= ACTIVITY_MS) reportActivity()
  }

  /** 重新載入畫面。瀏覽器自己的快捷鍵在正式版全部關閉，只有這個由我們提供；核心不受影響。 */
  function onkeydown(event: KeyboardEvent) {
    onactivity()
    if (!event.ctrlKey || event.shiftKey || event.altKey || event.metaKey || event.key.toLowerCase() !== 'r') return
    event.preventDefault()
    if (!event.repeat) void panel.flush().finally(() => location.reload())
  }
</script>

<svelte:window {onkeydown} onpointerdown={onactivity} onwheel={onactivity} />

<App {panel} {scenery} {controls} />
{#if controls.closing}
  <TrayNotice ontray={() => answer('tray')} onquit={() => answer('quit')} oncancel={() => (controls.closing = false)} />
{/if}

<script lang="ts">
  import type { ComponentProps } from 'svelte'
  import App from './App.svelte'
  import Notice from './components/Notice.svelte'
  import TrayNotice from './components/TrayNotice.svelte'
  import { t } from './i18n/index.svelte.ts'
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

  /** 編輯版面還沒完成，按下時要說明，不能沒有反應。 */
  let notice = $state(false)

  /** 選過之後就不再說明。 */
  function answer(how: 'tray' | 'quit') {
    controls.closing = false
    panel.updateSettings({ trayNoticeShown: true, closeToTray: how === 'tray' })
    controls.leave(how)
  }

  // 還不能進編輯版面，所以在說明旁邊提供找回隱藏項目的方法
  const showHidden = $derived(
    panel.hasHidden ? { label: t('showHidden'), run: () => panel.showHidden() } : undefined,
  )
</script>

<App {panel} {scenery} {controls} onedit={() => (notice = true)} />
{#if controls.closing}
  <TrayNotice ontray={() => answer('tray')} onquit={() => answer('quit')} oncancel={() => (controls.closing = false)} />
{/if}
{#if notice}
  <Notice text={t('editNotReady')} action={showHidden} onclose={() => (notice = false)} />
{/if}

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

  /** 編輯版面與設定頁還沒完成，按下時要說明，不能沒有反應。 */
  let notice = $state<'edit' | 'settings' | null>(null)

  // 還不能進編輯版面，所以在說明旁邊提供找回隱藏項目的方法
  const showHidden = $derived(
    notice === 'edit' && panel.hasHidden ? { label: t('showHidden'), run: () => panel.showHidden() } : undefined,
  )
</script>

<App {panel} {controls} onedit={() => (notice = 'edit')} onsettings={() => (notice = 'settings')} />
{#if notice}
  {#key notice}
    <Notice
      text={t(notice === 'edit' ? 'editNotReady' : 'settingsNotReady')}
      action={showHidden}
      onclose={() => (notice = null)}
    />
  {/key}
{/if}

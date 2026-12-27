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

  /** 編輯版面還沒完成，按下時要說明，不能沒有反應。 */
  let notice = $state(false)

  // 還不能進編輯版面，所以在說明旁邊提供找回隱藏項目的方法
  const showHidden = $derived(
    panel.hasHidden ? { label: t('showHidden'), run: () => panel.showHidden() } : undefined,
  )
</script>

<App {panel} {controls} onedit={() => (notice = true)} />
{#if notice}
  <Notice text={t('editNotReady')} action={showHidden} onclose={() => (notice = false)} />
{/if}

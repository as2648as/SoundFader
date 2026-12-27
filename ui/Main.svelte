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
</script>

<App {panel} {controls} onsettings={() => (notice = true)} />
{#if notice}<Notice text={t('settingsNotReady')} onclose={() => (notice = false)} />{/if}

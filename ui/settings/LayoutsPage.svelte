<!-- 選主畫面的排法並改它的選項；和狀態列的排法面板改的是同一份設定 -->
<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { Measured } from '../layout/arranging.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import ModulePage from './ModulePage.svelte'

  interface Props {
    panel: Panel
    /** 開啟設定前，主畫面上推桿的大小；沒有顯示推桿時沒有。 */
    measured?: Measured
  }

  let { panel, measured }: Props = $props()
</script>

<ModulePage
  {panel}
  ability="layouts"
  title={t('layoutsPage')}
  icon="view-dashboard-outline"
  modules={panel.layouts}
  current={panel.layout}
  note={panel.layouts.length === 0 ? t('noLayouts') : undefined}
  fields={panel.layoutFields}
  values={panel.layoutOptions}
  {measured}
  onchoose={panel.chooseLayout}
  onpreview={panel.previewLayoutOption}
  onoption={panel.setLayoutOption}
  onreset={panel.resetLayout}
/>

<!-- 選排法並改它的選項，主畫面與系統匣小面板共用這一頁的內容；主畫面的和狀態列的排法面板改的是同一份設定 -->
<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { Measured } from '../layout/arranging.ts'
  import type { Look } from '../state/look.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import ModulePage from './ModulePage.svelte'

  interface Props {
    panel: Panel
    /** 改哪一個畫面的；沒寫時是主畫面。 */
    look?: Look
    /** 開啟設定前，主畫面上推桿的大小；沒有顯示推桿時沒有。 */
    measured?: Measured
  }

  let { panel, look = panel.look, measured }: Props = $props()
</script>

<ModulePage
  {panel}
  ability="layouts"
  title={t('layoutsPage')}
  icon="view-dashboard-outline"
  modules={panel.layouts}
  current={look.layout}
  note={panel.layouts.length === 0 ? t('noLayouts') : undefined}
  fields={look.layoutFields}
  values={look.layoutOptions}
  {measured}
  onchoose={look.chooseLayout}
  onpreview={look.previewLayoutOption}
  onoption={look.setLayoutOption}
  onreset={look.resetLayout}
/>

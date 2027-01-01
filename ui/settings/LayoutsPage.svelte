<!-- 選主畫面的排法並改它的選項，和狀態列的排法面板改的是同一份設定；以及系統匣小面板的排法 -->
<script lang="ts">
  import { locale, t } from '../i18n/index.svelte.ts'
  import { textOf, type Measured } from '../layout/arranging.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import ModulePage from './ModulePage.svelte'
  import Card from './parts/Card.svelte'
  import Pick from './parts/Pick.svelte'

  interface Props {
    panel: Panel
    /** 開啟設定前，主畫面上推桿的大小；沒有顯示推桿時沒有。 */
    measured?: Measured
  }

  let { panel, measured }: Props = $props()

  const layouts = $derived(panel.layouts.map(({ id, name }) => ({ value: id, label: textOf(name, locale.current) })))
  const { flyout } = $derived(panel.settings)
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
>
  {#if layouts.length > 0}
    <Card icon="tray-arrow-down" title={t('flyout')} note={t('flyoutNote')}>
      {#snippet control()}
        <Pick label={t('flyout')} options={layouts} value={flyout} list onchange={(flyout) => panel.updateSettings({ flyout })} />
      {/snippet}
    </Card>
  {/if}
</ModulePage>

<!-- 系統匣小面板的排法、樣式與已隱藏的項目，和主畫面各自設定；這一頁開著時，小面板留著讓使用者看到改變 -->
<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import { hiddenOn } from '../state/hidden.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { FlyoutPreview } from '../state/window.svelte.ts'
  import HiddenList from './HiddenList.svelte'
  import LayoutsPage from './LayoutsPage.svelte'
  import Card from './parts/Card.svelte'
  import Section from './parts/Section.svelte'
  import Toggle from './parts/Toggle.svelte'
  import StylesPage from './StylesPage.svelte'

  let { panel, preview }: { panel: Panel; preview: FlyoutPreview } = $props()

  const look = $derived(panel.looks.flyout)
  const hidden = $derived(panel.plugins.flatMap(({ id }) => hiddenOn('flyout', panel, id)))

  $effect(() => {
    const { keepPreview } = preview
    keepPreview(true)
    return () => keepPreview(false)
  })
</script>

<Section>
  <Card icon="eye-outline" title={t('previewFlyout')} note={t('previewFlyoutNote')}>
    {#snippet control()}<Toggle waits label={t('previewFlyout')} checked={preview.previewing} onchange={preview.preview} />{/snippet}
  </Card>
</Section>
<LayoutsPage {panel} {look} />
<StylesPage {panel} {look} />
<Section><HiddenList items={hidden} /></Section>

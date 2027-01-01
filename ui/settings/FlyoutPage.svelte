<!-- 系統匣小面板的排法、樣式與已隱藏的項目，和主畫面各自設定 -->
<script lang="ts">
  import { hiddenOn } from '../state/hidden.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import HiddenList from './HiddenList.svelte'
  import LayoutsPage from './LayoutsPage.svelte'
  import Section from './parts/Section.svelte'
  import StylesPage from './StylesPage.svelte'

  let { panel }: { panel: Panel } = $props()

  const look = $derived(panel.looks.flyout)
  const hidden = $derived(panel.plugins.flatMap(({ id }) => hiddenOn('flyout', panel, id)))
</script>

<LayoutsPage {panel} {look} />
<StylesPage {panel} {look} />
<Section><HiddenList items={hidden} /></Section>

<!-- 系統匣小面板的排法與樣式，和主畫面各自設定 -->
<script lang="ts">
  import type { Panel } from '../state/panel.svelte.ts'
  import LayoutsPage from './LayoutsPage.svelte'
  import StylesPage from './StylesPage.svelte'

  let { panel }: { panel: Panel } = $props()

  const look = $derived(panel.looks.flyout)
</script>

<LayoutsPage {panel} {look} />
<StylesPage {panel} {look} />

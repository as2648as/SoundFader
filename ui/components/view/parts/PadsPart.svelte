<!-- 整個自訂按鈕區；沒有按鈕時不顯示，編輯版面時才有地方新增 -->
<script lang="ts">
  import PadEditor from '../../edit/PadEditor.svelte'
  import { editorRows, usedRows } from '../../../layout/pads.ts'
  import { padRowHeight } from '../../../layout/sizes.ts'
  import PadArea from '../../PadArea.svelte'
  import SizeEdge from '../../SizeEdge.svelte'
  import type { PartUi } from '../parts.svelte.ts'

  let { ui }: { ui: Pick<PartUi, 'panel' | 'popups'> } = $props()

  const { panel, popups } = $derived(ui)
  const { editor } = $derived(panel)
  const open = $derived(!panel.isFolded('pads'))

  let area = $state<HTMLElement>()
  /** 主畫面的高度，不含放在底部的側欄。 */
  let height = $state(0)
  const rowHeight = $derived(padRowHeight(panel.sizeOf('padRow'), usedRows(panel.pads), height))

  $effect(() => {
    const region = area?.closest<HTMLElement>('[data-region]')
    if (!region) return
    const side = editor.selection ? region.querySelector<HTMLElement>('[data-inspector] > aside') : null
    const measure = () => {
      const isBelow = side !== null && getComputedStyle(side).position !== 'absolute'
      height = region.clientHeight - (isBelow ? side.offsetHeight : 0)
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(region)
    if (side) observer.observe(side)
    return () => observer.disconnect()
  })

  function toggle() {
    if (open) editor.padsClosed()
    panel.fold('pads', open)
  }
</script>

{#if panel.pads.length > 0 || editor.active}
  {#snippet padEditor()}<PadEditor {editor} pads={panel.pads} {rowHeight} />{/snippet}
  {#snippet edge()}
    <SizeEdge
      {panel}
      name="padRow"
      value={rowHeight}
      grows="up"
      scale={1 / (editor.active ? editorRows : usedRows)(panel.pads)}
      measure={() => rowHeight}
    />
  {/snippet}
  <PadArea
    bind:area
    pads={panel.pads}
    {open}
    {rowHeight}
    {edge}
    menuPad={popups.menuPad}
    ontoggle={toggle}
    onpress={popups.pressPad}
    onrelease={(id) => panel.releasePad(id)}
    editor={editor.active ? padEditor : undefined}
  />
{/if}

<!-- 整個自訂按鈕區；沒有按鈕時不顯示，編輯版面時才有地方新增 -->
<script lang="ts">
  import PadEditor from '../../edit/PadEditor.svelte'
  import PadArea from '../../PadArea.svelte'
  import type { PartUi } from '../parts.svelte.ts'

  let { ui }: { ui: Pick<PartUi, 'panel' | 'popups'> } = $props()

  const { panel, popups } = $derived(ui)
  const { editor } = $derived(panel)
  const open = $derived(panel.settings.padsOpen)

  function toggle() {
    if (open) editor.padsClosed()
    panel.updateSettings({ padsOpen: !open })
  }
</script>

{#if panel.pads.length > 0 || editor.active}
  {#snippet padEditor()}<PadEditor {editor} pads={panel.pads} />{/snippet}
  <PadArea
    pads={panel.pads}
    {open}
    menuPad={popups.menuPad}
    ontoggle={toggle}
    onpress={(id) => panel.pressPad(id)}
    onrelease={(id) => panel.releasePad(id)}
    onmenu={popups.openPadMenu}
    editor={editor.active ? padEditor : undefined}
  />
{/if}

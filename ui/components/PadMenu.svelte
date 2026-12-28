<script lang="ts">
  import { placePadMenu } from '../layout/popup.ts'
  import type { PadView } from '../state/view.ts'
  import Menu from './base/Menu.svelte'

  interface Props {
    pad: PadView
    /** 按鈕在面板內的位置。 */
    anchor: { left: number; top: number; width: number; height: number }
    panel: { width: number; height: number }
    onchoose: (option: number) => void
  }

  let { pad, anchor, panel, onchoose }: Props = $props()

  const place = $derived(placePadMenu(anchor, panel))
  const sections = $derived([
    {
      heading: null,
      items: pad.options.map((label, index) => ({
        id: String(index),
        label,
        note: '',
        kind: 'radio' as const,
        checked: index === pad.current,
        enabled: true,
      })),
    },
  ])
</script>

<div
  class="popup"
  data-popup
  style:left="{place.left}px"
  style:bottom="{place.bottom}px"
  style:width="{place.width}px"
  style:max-height="{place.maxHeight}px"
>
  <Menu label={pad.text} {sections} onchoose={(id) => onchoose(Number(id))} />
</div>

<style>
  .popup {
    --menu-gap: 2px;
    --menu-size: 14px;
    --menu-item: 34px;
    --menu-padding: 5px 12px 5px 8px;

    position: absolute;
    display: flex;
    flex-direction: column;
    z-index: 15;
  }
</style>

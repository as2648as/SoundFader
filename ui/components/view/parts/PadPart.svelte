<!-- 單獨一顆自訂按鈕，填滿插件的元素 -->
<script lang="ts">
  import Pad from '../../Pad.svelte'
  import type { PartProps } from '../parts.svelte.ts'

  let { ui, part }: PartProps<{ id: string }> = $props()

  const { panel, popups } = $derived(ui)
  const pad = $derived(panel.pads.find(({ id }) => id === part.id))
</script>

{#if pad}
  <div class="one">
    <Pad
      {pad}
      menuOpen={popups.menuPad === pad.id}
      onpress={() => panel.pressPad(pad.id)}
      onrelease={() => panel.releasePad(pad.id)}
      onmenu={(anchor) => popups.openPadMenu(pad.id, anchor)}
    />
  </div>
{/if}

<style>
  .one {
    display: flex;
    width: 100%;
    height: 100%;

    > :global(.pad) {
      flex: 1;
    }
  }
</style>

<!-- 一支推桿：完整的填滿插件的元素，精簡的照樣式的大小 -->
<script lang="ts">
  import type { FaderPart } from '../../../layout-plugins/view.ts'
  import Slot from '../../fader/Slot.svelte'
  import { menuFromEvent } from '../events.svelte.ts'
  import type { PartProps } from '../parts.svelte.ts'
  import { channelIn } from '../state.ts'

  let { ui, part }: PartProps<FaderPart> = $props()

  const { panel, popups } = $derived(ui)
  const channel = $derived(channelIn(panel, part.id))
  const horizontal = $derived(part.direction === 'horizontal')
</script>

{#if channel && !panel.look.stylePending}
  {#if part.place === 'compact'}
    <Slot {channel} look={panel.settings} events={ui.channels} horizontal place="compact" />
  {:else}
    <!-- 鍵盤可以從名稱開啟同一個選單 -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class={['one', { horizontal }]} oncontextmenu={menuFromEvent(popups.openChannelMenu)}>
      <Slot {channel} look={panel.settings} events={ui.channels} {horizontal} place={part.place ?? 'group'} />
    </div>
  {/if}
{/if}

<style>
  .one {
    display: flex;
    justify-content: center;
    width: 100%;
    height: 100%;

    &.horizontal {
      flex-direction: column;
    }
  }
</style>

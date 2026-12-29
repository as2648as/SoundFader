<!-- 選輸出的清單；換擺法時留在同一個元素 -->
<script lang="ts">
  import type { OutputsPart } from '../../../layout-plugins/view.ts'
  import OutputList from '../../OutputList.svelte'
  import OutputPicker from '../../OutputPicker.svelte'
  import OutputTabs from '../../OutputTabs.svelte'
  import type { PartProps } from '../parts.svelte.ts'

  let { ui, part }: PartProps<OutputsPart> = $props()

  const { panel, popups, outputs: events } = $derived(ui)
  const { groups } = $derived(panel)
  const selected = $derived(panel.selectedGroup?.id)

  // 換成別的擺法或移除後，展開的清單不能在回到選擇列時又出現
  $effect(() => {
    if (part.shape !== 'picker') return
    return () => {
      if (popups.outputsOpen) popups.openOutputs(false)
    }
  })
</script>

{#if selected !== undefined}
  <div class="outputs">
    {#if part.shape === 'tabs'}
      <OutputTabs {groups} {selected} {events} />
    {:else if part.shape === 'picker'}
      <OutputPicker {groups} {selected} {events} open={popups.outputsOpen} onopen={popups.openOutputs} />
    {:else}
      <OutputList {groups} {selected} shape={part.shape === 'icons' ? 'rail' : 'row'} {events} />
    {/if}
  </div>
{/if}

<style>
  /* 只用來放共同的樣式，排版仍看插件的元素 */
  .outputs {
    display: contents;

    /* 分頁、清單項目與選擇列的過載標示相同 */
    :global([data-output][data-overload]) {
      background-color: rgb(255 93 119 / 0.15);
      color: #ff8a9d;
    }
  }
</style>

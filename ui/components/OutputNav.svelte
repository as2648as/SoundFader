<script lang="ts">
  import type { Snippet } from 'svelte'
  import { LIST_WIDTH, listWidth, placementFor } from '../layout/outputs.ts'
  import type { Settings } from '../state/api.ts'
  import type { GroupView, OutputEvents } from '../state/view.ts'
  import OutputList from './OutputList.svelte'
  import OutputListEdge from './OutputListEdge.svelte'
  import OutputPicker from './OutputPicker.svelte'
  import OutputTabs from './OutputTabs.svelte'

  interface Props {
    groups: GroupView[]
    /** 目前的輸出；總覽已列出全部輸出，沒有目前的輸出，就不顯示切換的方式。 */
    selected: string | null
    position: Settings['outputPosition']
    /** 設定的清單寬度；放不下時畫面上會比較窄。 */
    wantedWidth: number
    showEngineInfo: boolean
    events: OutputEvents
    onresize: (width: number) => void
    /** 選擇列是否展開全部輸出。 */
    open: boolean
    onopen: (open: boolean) => void
    /** 內容區；換擺法時留在原處，不重新建立。 */
    children: Snippet
  }

  let { groups, selected, position, wantedWidth, showEngineInfo, events, onresize, open, onopen, children }: Props =
    $props()

  let panelWidth = $state<number>()
  let preview = $state<number | null>(null)

  const placement = $derived(
    selected === null || panelWidth === undefined ? null : placementFor(position, panelWidth),
  )
  const fit = (wanted: number) => listWidth(wanted, panelWidth!)
  const width = $derived(preview ?? fit(wantedWidth))
  const side = $derived(position === 'right' ? 'right' : 'left')

  // 換成別的擺法後，展開的清單不能在回到選擇列時又出現
  $effect(() => {
    if (open && placement !== 'picker') onopen(false)
  })
</script>

<div class={['layout', { beside: placement === 'list', reversed: side === 'right' }]} bind:clientWidth={panelWidth}>
  {#if selected !== null}
    {#if placement === 'tabs'}
      <OutputTabs {groups} {selected} {showEngineInfo} {events} />
    {:else if placement === 'list'}
      <OutputList
        {groups}
        {selected}
        shape={width === LIST_WIDTH.icons ? 'rail' : 'row'}
        {width}
        {showEngineInfo}
        {events}
      />
      <OutputListEdge {width} {side} {fit} onpreview={(to) => (preview = to)} onchange={onresize} />
    {:else if placement === 'picker'}
      <OutputPicker {groups} {selected} {showEngineInfo} {events} {open} {onopen} />
    {/if}
  {/if}
  {@render children()}
</div>

<style>
  .layout {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;

    &.beside {
      flex-direction: row;

      &.reversed {
        flex-direction: row-reverse;
      }
    }

    /* 分頁、清單項目與選擇列的過載標示相同 */
    :global([data-output][data-overload]) {
      background-color: rgb(255 93 119 / 0.15);
      color: #ff8a9d;
    }
  }

  :global([data-effects='full']) .layout :global([data-output]) {
    transition:
      background-color 0.7s ease-in-out,
      color 0.7s ease-in-out,
      box-shadow 0.7s ease-in-out;

    &:global([data-overload]) {
      transition-duration: 0.4s;
    }
  }
</style>

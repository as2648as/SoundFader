<!-- 自己畫的排法放在這裡，外層以排法為 key，換排法就重新建立 -->
<script lang="ts">
  import type { ReadyView } from '../../layout-plugins/view.ts'
  import type { Panel } from '../../state/panel.svelte.ts'
  import type { Popups, ViewEvents } from './events.svelte.ts'
  import { stagePlugin } from './plugin-stage.svelte.ts'

  interface Props {
    panel: Panel
    view: ReadyView
    events: ViewEvents
    popups: Popups
    placeInspector: (element: HTMLElement) => () => void
    /** 不能使用，已經改用備用的。 */
    onproblem: (view: ReadyView) => void
  }

  let { panel, view: given, events, popups, placeInspector, onproblem }: Props = $props()

  // 出錯時外層會先換成別的排法，這裡仍要知道是哪一種
  // svelte-ignore state_referenced_locally
  const view = given

  let target: HTMLElement

  // 要在排法放上之前準備好，它可能立刻指定要顯示哪些推桿
  // svelte-ignore state_referenced_locally
  $effect(() => {
    panel.picked = {}
    panel.actOnLayout = (action) => {
      if (action.kind !== 'action') return false
      return stage.attempt((mounted) => {
        mounted.act?.(action.key, action.id)
        return mounted.act !== undefined
      }) ?? false
    }
    panel.canActOnLayout = (key, id) => stage.attempt((mounted) => mounted.can?.(key, id) ?? true) ?? true
    panel.revealOnLayout = (id) => stage.attempt((mounted) => mounted.reveal?.(id) === true) ?? false
    return () => {
      panel.actOnLayout = null
      panel.canActOnLayout = null
      panel.revealOnLayout = null
    }
  })

  // svelte-ignore state_referenced_locally
  const stage = stagePlugin({
    item: view,
    target: () => target,
    options: () => panel.look.layoutOptions,
    setOption: panel.look.setLayoutOption,
    onfail: (reason) => panel.look.viewFailed(view, reason) && onproblem(view),
    panel,
    events,
    popups,
    placeInspector,
  })
</script>

<div class="stage" data-stage={view.id} bind:this={target}></div>

<style>
  .stage {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;

    > :global(*) {
      min-width: 0;
      min-height: 0;
    }
  }
</style>

<!-- 插件的小工具畫在這裡，外層以小工具為 key -->
<script lang="ts">
  import type { Panel } from '../../state/panel.svelte.ts'
  import type { Widget } from '../../widget-plugins/api.ts'
  import type { Popups, ViewEvents } from './events.svelte.ts'
  import { stagePlugin } from './plugin-stage.svelte.ts'

  interface Props {
    panel: Panel
    widget: Widget
    events: ViewEvents
    popups: Popups
  }

  let { panel, widget: given, events, popups }: Props = $props()

  // 出錯時外層會先拿掉它，這裡仍要知道是哪一個
  // svelte-ignore state_referenced_locally
  const widget = given

  let target: HTMLElement

  // svelte-ignore state_referenced_locally
  stagePlugin({
    item: widget,
    target: () => target,
    options: () => panel.widgetOptionsOf(widget),
    setOption: (key, value) => panel.setWidgetOption(widget, key, value),
    onfail: (reason) => panel.widgetFailed(widget, reason),
    panel,
    events,
    popups,
    // 側欄只屬於主畫面
    placeInspector: () => () => {},
  })
</script>

<div class="stage" bind:this={target}></div>

<style>
  .stage {
    display: flex;
    align-items: center;
    min-width: 0;
    height: 24px;
    line-height: 16px;

    > :global(*) {
      min-width: 0;
      max-width: 100%;
    }
  }
</style>

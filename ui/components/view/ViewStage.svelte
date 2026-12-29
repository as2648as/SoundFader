<!-- 自己畫的排法放在這裡，外層以排法為 key，換排法就重新建立 -->
<script lang="ts">
  import { getAllContexts, untrack } from 'svelte'
  import { locale } from '../../i18n/index.svelte.ts'
  import type { HostState, MountedView, ReadyView } from '../../layout-plugins/view.ts'
  import type { Panel } from '../../state/panel.svelte.ts'
  import { useMeters } from '../context.ts'
  import { channelIds } from '../output.ts'
  import type { Popups, ViewEvents } from './events.svelte.ts'
  import { createHost } from './host.svelte.ts'
  import { reuse, runnableOf, stateOf } from './state.ts'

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

  const context = getAllContexts()
  const board = useMeters()

  const ids = $derived(channelIds(...panel.groups))
  let overloaded = $state.raw<ReadonlySet<string>>(new Set())
  $effect(() =>
    board.watchOverloaded(
      () => ids,
      (now) => (overloaded = now),
    ),
  )

  const selection = $derived.by(() => {
    const { selection } = panel.editor
    return selection?.kind === 'channel' || selection?.kind === 'pad' ? selection.id : null
  })

  // 音量改變時整份都是新的物件，沒有改變的部分換回原本的，插件才不必全部重畫
  let lastState: HostState | undefined
  const current: HostState = $derived.by(
    () =>
      (lastState = reuse(
        lastState,
        stateOf({
          language: locale.current,
          groups: panel.groups,
          selected: panel.selectedGroup?.id ?? null,
          pads: panel.pads,
          runnable: runnableOf(panel.snapshot, panel.say),
          editing: { active: panel.editor.active, selected: selection },
          data: panel.sharedOf(view.id),
          soloButton: panel.settings.soloButton,
          overloaded,
        }),
      )),
  )
  let lastOptions: ReturnType<typeof panel.styleOptionsOf> | undefined
  const options = $derived.by(() => (lastOptions = reuse(lastOptions, panel.layoutOptions)))

  let target: HTMLElement
  let mounted: MountedView | null = null
  /** 通知插件資料改變了。 */
  let update: (() => void) | null = null

  function fail(reason: unknown) {
    if (panel.viewFailed(view, reason)) onproblem(view)
  }

  $effect(() =>
    // 插件的程式會讀取面板的狀態，不能因此變成這裡的依賴
    untrack(() => {
      const { host, close } = createHost({
        panel,
        board,
        events,
        popups,
        context,
        placeInspector,
        layout: view.id,
        state: () => current,
        onerror: fail,
      })
      const props = {
        host,
        get options() {
          return options
        },
      }
      try {
        mounted = view.mount(target, props, fail)
      } catch (error) {
        fail(error)
      }
      update = () => mounted?.update(props)
      panel.picked = {}
      panel.actOnLayout = (action) => {
        if (action.kind !== 'action' || !mounted?.act) return false
        attempt(() => mounted!.act!(action.key, action.id))
        return true
      }
      panel.revealOnLayout = (id) => attempt(() => mounted?.reveal?.(id) === true) ?? false
      // 畫面更新過一次，沒有停住
      const frame = requestAnimationFrame(() => panel.layoutRan(view))
      return () => {
        cancelAnimationFrame(frame)
        panel.actOnLayout = null
        panel.revealOnLayout = null
        update = null
        try {
          mounted?.unmount()
        } catch (error) {
          console.warn(`排法 ${view.id} 移除時發生錯誤`, error)
        }
        mounted = null
        close()
        target.replaceChildren()
      }
    }),
  )

  /** 執行插件的程式；出錯時改用備用的畫面。 */
  function attempt<T>(run: () => T): T | undefined {
    try {
      return run()
    } catch (error) {
      fail(error)
    }
  }

  // 剛放上時已經是最新的
  let shown: unknown[] = []
  $effect(() => {
    const next = [current, options]
    untrack(() => {
      const isFirst = shown.length === 0
      const same = next.every((one, index) => one === shown[index])
      shown = next
      if (!isFirst && !same) attempt(() => update?.())
    })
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

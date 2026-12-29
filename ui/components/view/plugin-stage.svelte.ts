/** 把插件畫的內容放上畫面、資料改變時通知它，並在移除時收尾；自己畫的排法與小工具共用。 */
import { getAllContexts, untrack } from 'svelte'
import type { OptionValue } from '../../layout-plugins/api.ts'
import type { HostState, ViewProps } from '../../layout-plugins/view.ts'
import { useMeters } from '../context.ts'
import { useHostStates } from './host-states.svelte.ts'
import { createHost, type HostSetup } from './host.svelte.ts'
import { reuse } from './state.ts'

interface Drawn {
  update(props: ViewProps): void
  unmount(): void
}

interface StageSetup<Mounted> extends Pick<HostSetup, 'panel' | 'events' | 'popups' | 'placeInspector' | 'setOption'> {
  item: { id: string; mount(target: HTMLElement, props: ViewProps, onerror: (error: unknown) => void): Mounted }
  target: () => HTMLElement
  /** 已經補上預設值的選項。 */
  options: () => Record<string, OptionValue>
  /** 插件的程式拋出錯誤，不能再使用。 */
  onfail: (reason: unknown) => void
}

/** 在元件建立時呼叫；元件移除時一起收尾。`attempt` 執行插件的其他程式，還沒放上或出錯時沒有結果。 */
export function stagePlugin<Mounted extends Drawn>({ item, target, options: given, onfail, ...setup }: StageSetup<Mounted>) {
  const { panel } = setup
  const context = getAllContexts()
  const board = useMeters()
  const states = useHostStates()

  let lastState: HostState | undefined
  const state = $derived.by(() => (lastState = reuse(lastState, { ...states.current, data: panel.sharedOf(item.id) })))
  let lastOptions: Record<string, OptionValue> | undefined
  const options = $derived.by(() => (lastOptions = reuse(lastOptions, given())))

  let mounted: Mounted | undefined
  /** 通知插件資料改變了。 */
  let update: (() => void) | undefined

  function attempt<Result>(run: (mounted: Mounted) => Result): Result | undefined {
    if (!mounted) return undefined
    try {
      return run(mounted)
    } catch (error) {
      onfail(error)
    }
  }

  $effect(() =>
    // 插件的程式會讀取面板的狀態，不能因此變成這裡的依賴
    untrack(() => {
      const release = states.use()
      const element = target()
      const { host, close } = createHost({ ...setup, id: item.id, board, context, state: () => state, onerror: onfail })
      const props = {
        host,
        get options() {
          return options
        },
      }
      try {
        mounted = item.mount(element, props, onfail)
      } catch (error) {
        onfail(error)
      }
      update = () => attempt((drawn) => drawn.update(props))
      return () => {
        try {
          mounted?.unmount()
        } catch (error) {
          console.warn(`${item.id} 移除時發生錯誤`, error)
        }
        mounted = update = undefined
        close()
        element.replaceChildren()
        release()
      }
    }),
  )

  // 剛放上時已經是最新的
  let shown: unknown[] = []
  $effect(() => {
    const next = [state, options]
    untrack(() => {
      const isFirst = shown.length === 0
      const same = next.every((one, index) => one === shown[index])
      shown = next
      if (!isFirst && !same) update?.()
    })
  })

  return { attempt }
}

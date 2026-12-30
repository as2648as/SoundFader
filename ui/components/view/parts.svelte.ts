/** 自己畫的排法與小工具使用的現成零件：把內建畫面的元件放進插件的元素。 */
import { mount, unmount, untrack, type Component } from 'svelte'
import type { ControlsPart, Part, Parts, ScrollPart } from '../../layout-plugins/view.ts'
import type { MeterBoard } from '../../state/meters.ts'
import type { Panel } from '../../state/panel.svelte.ts'
import type { ChannelEvents } from '../../state/view.ts'
import { StyleControls } from '../fader/controls.ts'
import { fadeEdges } from '../panel-layout.ts'
import { watchPanning } from '../panning.ts'
import { menuFromEvent, type Popups, type ViewEvents } from './events.svelte.ts'
import ChipPart from './parts/ChipPart.svelte'
import FaderPart from './parts/FaderPart.svelte'
import GripPart from './parts/GripPart.svelte'
import GroupPart from './parts/GroupPart.svelte'
import OutputsPart from './parts/OutputsPart.svelte'
import PadPart from './parts/PadPart.svelte'
import PadsPart from './parts/PadsPart.svelte'
import TitlePart from './parts/TitlePart.svelte'
import { channelIn } from './state.ts'

export interface PartsHost {
  panel: Panel
  board: MeterBoard
  events: ViewEvents
  popups: Popups
  /** 主程式元件需要的 context；零件不在同一棵元件樹裡，要另外帶過去。 */
  context: Map<unknown, unknown>
  /** 把編輯版面的側欄移到這個元素；回傳移回原處的函式。 */
  placeInspector: (element: HTMLElement) => () => void
  /** 記住要收尾的東西，見 host.svelte.ts。 */
  lease: (stop: () => void) => () => void
  isClosed: () => boolean
  /** 插件給的程式在執行時拋出錯誤。 */
  onerror: (error: unknown) => void
}

/** 零件的元件都收到這些。 */
export interface PartProps<Props> {
  ui: PartUi
  /** 插件的元素，元件畫在它裡面。 */
  element: HTMLElement
  part: Props
}

export interface PartUi {
  panel: Panel
  popups: Popups
  readonly channels: ChannelEvents
  readonly outputs: ViewEvents['outputs']
  onerror: PartsHost['onerror']
}

const NOTHING = { update() {}, destroy() {} }

export function createParts(
  { panel, events, popups, context, placeInspector, lease, isClosed, onerror, hold }: PartsHost & { hold: ChannelEvents['hold'] },
): Parts {
  /** 排法移除時還按著的推桿要放開，所以「按住」要經過接口。 */
  const channels = $derived({ ...events.channels, hold })
  const ui: PartUi = {
    panel,
    popups,
    onerror,
    get channels() {
      return channels
    },
    get outputs() {
      return events.outputs
    },
  }

  const drawn =
    <Props>(part: Component<PartProps<Props>>): Part<Props> =>
    (element, first) => {
      if (isClosed()) return NOTHING
      let props = $state.raw(first)
      const instance = mount(part, {
        target: element,
        context,
        props: {
          ui,
          element,
          get part() {
            return props
          },
        },
      })
      return { update: (next) => (props = next), destroy: lease(() => void unmount(instance)) }
    }

  /** 只加上屬性與監聽，不畫東西。`run` 回傳移除的函式。 */
  const attached =
    <Props>(run: (element: HTMLElement, props: () => Props) => () => void): Part<Props> =>
    (element, first) => {
      if (isClosed()) return NOTHING
      let props = $state.raw(first)
      return { update: (next) => (props = next), destroy: lease(run(element, () => props)) }
    }

  return {
    fader: drawn(FaderPart),
    group: drawn(GroupPart),
    title: drawn(TitlePart),
    outputs: drawn(OutputsPart),
    pads: drawn(PadsPart),
    pad: drawn(PadPart),
    grip: drawn(GripPart),
    chip: drawn(ChipPart),
    drag: attached((element, props) => events.move.source(element, () => props().id)),
    drop: attached((element, props) => events.move.target(element, () => props().id)),
    controls: attached((element, props) => attachControls(element, props, ui)),
    scroll: attached((element, props) => watchScroll(element, props)),
    workspace: attached((element) => {
      element.setAttribute('data-workspace', '')
      const back = placeInspector(element)
      return () => {
        element.removeAttribute('data-workspace')
        back()
      }
    }),
  }
}

/** 自己畫的推桿：操作和樣式插件用同一份。 */
function attachControls(element: HTMLElement, props: () => ControlsPart, ui: PartUi): () => void {
  return $effect.root(() => {
    const { id, kind } = $derived(props())
    const channel = $derived(channelIn(ui.panel, id))
    const exists = $derived(channel !== undefined)

    const controls = new StyleControls(
      () => ({
        channel: channel!,
        horizontal: props().direction === 'horizontal',
        step: ui.panel.settings.step,
        fineStep: ui.panel.settings.fineStep,
        events: ui.channels,
      }),
      { hovered: () => {}, dragging: (on) => element.toggleAttribute('data-dragging', on) },
    )
    $effect(() => {
      const [wanted, shown] = [kind, id]
      if (!exists) return
      if (wanted !== 'channel') return untrack(() => controls.attachments[wanted](element) as () => void)
      const onmenu = menuFromEvent(ui.popups.openChannelMenu)
      element.dataset.channel = shown
      element.addEventListener('contextmenu', onmenu)
      return () => {
        element.removeAttribute('data-channel')
        element.removeEventListener('contextmenu', onmenu)
      }
    })
    // 放上之後才更新；推桿、語言或設定改變時也要更新
    $effect(() => {
      void kind
      if (exists) controls.update()
    })
  })
}

function watchScroll(element: HTMLElement, props: () => ScrollPart): () => void {
  element.setAttribute('data-scroll', '')
  const stopPanning = watchPanning(element)
  const update = () => {
    const isFading = props()?.fade === true
    element.toggleAttribute('data-fades', isFading)
    if (isFading) fadeEdges(element)
  }
  update()
  // 內容的大小改變時，還有沒有內容也會跟著變
  const sizes = new ResizeObserver(update)
  const observe = () => {
    sizes.disconnect()
    for (const one of [element, ...element.children]) sizes.observe(one)
  }
  const children = new MutationObserver(observe)
  children.observe(element, { childList: true })
  observe()
  element.addEventListener('scroll', update)
  return () => {
    stopPanning()
    sizes.disconnect()
    children.disconnect()
    element.removeEventListener('scroll', update)
    for (const name of ['data-scroll', 'data-fades', 'data-more-above', 'data-more-below']) element.removeAttribute(name)
  }
}

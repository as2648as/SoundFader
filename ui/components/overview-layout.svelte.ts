import { flushSync } from 'svelte'
import type { Box, Direction, Fader, Form, Group, Input, Json, LayoutPlugin, OptionValue, Result } from '../layout-plugins/api.ts'
import { optionsOf, runArrange, settle, TooSlow } from '../layout/arranging.ts'
import { FALLBACK_LAYOUT } from '../layout/fallback.ts'
import { formsOf, sizesOf, type Content } from '../layout/group-size.ts'
import { Glide } from './glide.ts'
import { fitTitles } from './panel-layout.ts'

const GAP = 10

/** 要排列的內容，由畫面整理。 */
export interface Wanted {
  plugin: LayoutPlugin
  /** 存檔的選項。 */
  options: Record<string, OptionValue> | undefined
  direction: Direction
  fixedHeight: boolean
  shared: Json
  groups: { id: string; hidden: boolean; faders: Fader[]; content: Content; data: Json }[]
}

/** 目前畫面上的排列。 */
export interface Placed {
  plugin: LayoutPlugin
  /** 高度是實際量到的。 */
  input: Input
  result: Result
}

const cardsIn = (cards: HTMLElement) =>
  new Map([...cards.querySelectorAll<HTMLElement>(':scope > [data-group]')].map((card) => [card.dataset.group!, card]))

/**
 * 總覽的排列流程：先決定寬度與呈現方式，依此畫出來並量出高度，最後放到定位。
 * 寬度不受高度影響，所以固定算兩次就會完成，不會反覆重算。
 */
export class OverviewLayout {
  /** 各群組要用哪一種方式畫。 */
  forms = $state.raw<Record<string, Form>>({})
  guides = $state.raw<Result['guides']>()
  placed: Placed | null = null
  #wanted: () => Wanted
  #onproblem: (plugin: LayoutPlugin) => void
  #onran: (plugin: LayoutPlugin) => void
  #glide = new Glide()
  #reported = new Set<string>()
  #slow = new Set<string>()

  /** `onproblem` 在某種排法第一次改用備援時呼叫，每種只有一次；`onran` 每次執行後都呼叫。 */
  constructor(wanted: () => Wanted, on: { problem: (plugin: LayoutPlugin) => void; ran: (plugin: LayoutPlugin) => void }) {
    this.#wanted = wanted
    this.#onproblem = on.problem
    this.#onran = on.ran
  }

  /** `dragged` 正跟著滑鼠移動，不播放動畫。 */
  update(cards: HTMLElement, animated: boolean, dragged?: string) {
    const view = cards.parentElement
    // 視窗縮到最小時沒有大小
    if (!view?.clientWidth) return
    const elements = cardsIn(cards)
    const before = animated ? this.#glide.before(cards, elements) : null
    this.#glide.stop()
    const wanted = this.#wanted()
    const boxes = this.#attempt(wanted, view, cards, elements)
    this.#glide.play(before, elements, boxes, dragged)
  }

  #attempt(wanted: Wanted, view: HTMLElement, cards: HTMLElement, elements: Map<string, HTMLElement>) {
    const { plugin } = wanted
    if (!this.#slow.has(plugin.id)) {
      try {
        return this.#place(plugin, wanted, view, cards, elements)
      } catch (error) {
        console.warn(`排法 ${plugin.id} 沒有算出正確的結果`, error)
        if (error instanceof TooSlow) this.#slow.add(plugin.id)
        if (!this.#reported.has(plugin.id)) {
          this.#reported.add(plugin.id)
          this.#onproblem(plugin)
        }
      } finally {
        this.#onran(plugin)
      }
    }
    return this.#place(FALLBACK_LAYOUT, wanted, view, cards, elements)
  }

  #place(
    plugin: LayoutPlugin,
    { plugin: chosen, options, direction, fixedHeight, shared: saved, groups }: Wanted,
    view: HTMLElement,
    cards: HTMLElement,
    elements: Map<string, HTMLElement>,
  ): Record<string, Box> {
    const area = { width: view.clientWidth, height: view.clientHeight }
    const contents = new Map(groups.map(({ id, content }) => [id, content]))
    const part = (plugin: LayoutPlugin, chosenOptions: Wanted['options'], isHidden: boolean) => ({
      plugin,
      input: {
        area,
        gap: GAP,
        direction,
        fixedHeight,
        options: optionsOf(plugin, chosenOptions),
        groups: groups
          .filter(({ hidden }) => hidden === isHidden)
          .map(({ id, faders, content, data }): Group => ({
            id,
            folded: content.folded,
            faders,
            forms: formsOf(content),
            data: plugin === chosen ? data : null,
          })),
        shared: plugin === chosen && !isHidden ? saved : null,
      } satisfies Input,
    })
    // 編輯時列出的隱藏群組不交給排法，固定接在最後面
    const parts = [part(plugin, plugin === chosen ? options : undefined, false), part(FALLBACK_LAYOUT, undefined, true)]
    const firsts = parts.map(({ plugin, input }) => runArrange(plugin, input))
    const wanted = Object.fromEntries(firsts.flatMap(({ boxes }) => Object.entries(boxes)))

    this.#draw(wanted)
    for (const [id, card] of elements) {
      card.style.width = `${wanted[id].width}px`
      card.style.removeProperty('height')
      card.removeAttribute('data-short')
    }
    for (const name of ['--row-height', '--master-row-height']) view.style.removeProperty(name)
    fitTitles(view)
    const inputs = parts.map(({ input }) => ({
      ...input,
      groups: input.groups.map((group) => {
        const { form } = wanted[group.id]
        const sizes = sizesOf(form, contents.get(group.id)!, elements.get(group.id)!.offsetHeight)
        return { ...group, forms: { ...group.forms, [form]: sizes } }
      }),
    }))
    const [shown, hidden] = parts.map(({ plugin }, index) => settle(plugin, inputs[index], firsts[index]))

    const boxes = { ...shown.boxes }
    const top = shown.height > 0 ? shown.height + GAP : 0
    for (const [id, box] of Object.entries(hidden.boxes)) boxes[id] = { ...box, y: box.y + top }
    for (const { id, forms } of inputs.flatMap(({ groups }) => groups)) {
      const { x, y, height, form } = boxes[id]
      const card = elements.get(id)!
      Object.assign(card.style, { left: `${x}px`, top: `${y}px`, height: `${height}px` })
      card.toggleAttribute('data-short', height < forms[form]!.natural.height)
    }
    cards.style.height = `${hidden.height > 0 ? top + hidden.height : shown.height}px`
    this.guides = shown.guides
    this.placed = { plugin, input: inputs[0], result: shown }
    return boxes
  }

  /** 呈現方式改變時，先畫出來才量得到高度。 */
  #draw(boxes: Record<string, Box>) {
    const ids = Object.keys(boxes)
    if (ids.length === Object.keys(this.forms).length && ids.every((id) => boxes[id].form === this.forms[id])) return
    this.forms = Object.fromEntries(ids.map((id) => [id, boxes[id].form]))
    flushSync()
  }
}

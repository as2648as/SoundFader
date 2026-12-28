import { flushSync } from 'svelte'
import type { Box, Direction, Fader, Form, Input, Json, LayoutPlugin, OptionValue, Result, Section } from '../layout-plugins/api.ts'
import { isInSection, optionsOf, prepare, runArrange, settle, TooSlow, type Picked } from '../layout/arranging.ts'
import { FALLBACK_LAYOUT } from '../layout/fallback.ts'
import { sizesOf, type Content } from '../layout/group-size.ts'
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
  groups: {
    id: string
    hidden: boolean
    folded: boolean
    faders: Fader[]
    /** 顯示排法挑選的推桿時要畫的內容；沒有挑選時是預設的。 */
    contentOf: (picked: string[] | undefined) => Content
    data: Json
  }[]
}

interface Events {
  /** 某種排法第一次沒有算出正確的結果；每種只有一次。 */
  problem: (plugin: LayoutPlugin) => void
  /** 每次執行後都呼叫。 */
  ran: (plugin: LayoutPlugin) => void
  /** 排法挑選的推桿改變了，要馬上照著畫。 */
  picked: (picked: Picked) => void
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
 * 總覽的排列流程：先挑選推桿，再決定寬度與呈現方式，依此畫出來並量出高度，最後放到定位。
 * 寬度不受高度影響，所以固定算兩次就會完成，不會反覆重算。
 */
export class OverviewLayout {
  /** 各群組要用哪一種方式畫。 */
  forms = $state.raw<Record<string, Form>>({})
  guides = $state.raw<Result['guides']>()
  /** 區塊的外框，以及裡面有哪些群組。 */
  sections = $state.raw<(Section & { groups: string[] })[]>([])
  placed: Placed | null = null
  #wanted: () => Wanted
  #on: Events
  /** 畫面上的呈現方式與推桿。 */
  #drawn = ''
  #glide = new Glide()
  #reported = new Set<string>()
  #slow = new Set<string>()

  constructor(wanted: () => Wanted, on: Events) {
    this.#wanted = wanted
    this.#on = on
  }

  /** `dragged` 正跟著滑鼠移動，不播放動畫。 */
  update(cards: HTMLElement, animated: boolean, dragged?: string) {
    const view = cards.parentElement
    // 視窗縮到最小時沒有大小
    if (!view?.clientWidth) return
    const elements = cardsIn(cards)
    const before = animated ? this.#glide.before(cards, elements) : null
    this.#glide.stop()
    cards.toggleAttribute('data-animated', before !== null)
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
        if (error instanceof TooSlow) this.#slow.add(plugin.id)
        this.#report(plugin, error)
      } finally {
        this.#on.ran(plugin)
      }
    }
    return this.#place(FALLBACK_LAYOUT, wanted, view, cards, elements)
  }

  #report(plugin: LayoutPlugin, reason: unknown) {
    console.warn(`排法 ${plugin.id} 沒有算出正確的結果`, reason)
    if (this.#reported.has(plugin.id)) return
    this.#reported.add(plugin.id)
    this.#on.problem(plugin)
  }

  #place(
    plugin: LayoutPlugin,
    { plugin: chosen, options, direction, fixedHeight, shared: saved, groups }: Wanted,
    view: HTMLElement,
    cards: HTMLElement,
    elements: Map<string, HTMLElement>,
  ): Record<string, Box> {
    const area = { width: view.clientWidth, height: view.clientHeight }
    const contents = new Map<string, Content>()
    const contentOf = (id: string, picked: string[] | undefined) => {
      const content = groups.find((group) => group.id === id)!.contentOf(picked)
      contents.set(id, content)
      return content
    }
    const part = (plugin: LayoutPlugin, chosenOptions: Wanted['options'], isHidden: boolean) => ({
      plugin,
      ...prepare(
        plugin,
        {
          area,
          gap: GAP,
          direction,
          fixedHeight,
          options: optionsOf(plugin, chosenOptions),
          groups: groups
            .filter(({ hidden }) => hidden === isHidden)
            .map(({ id, folded, faders, data }) => ({ id, folded, faders, data: plugin === chosen ? data : null })),
          shared: plugin === chosen && !isHidden ? saved : null,
        },
        contentOf,
      ),
    })
    // 編輯時列出的隱藏群組不交給排法，固定接在最後面
    const parts = [part(plugin, plugin === chosen ? options : undefined, false), part(FALLBACK_LAYOUT, undefined, true)]
    const [{ picked, problems }] = parts
    if (problems.length > 0) this.#report(plugin, problems)
    const firsts = parts.map(({ plugin, input }) => runArrange(plugin, input))
    const wanted = Object.fromEntries(firsts.flatMap(({ boxes }) => Object.entries(boxes)))

    this.#draw(wanted, picked)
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
    this.sections = (shown.sections ?? []).map((section) => ({
      ...section,
      groups: Object.keys(shown.boxes).filter((id) => isInSection(shown.boxes[id], section)),
    }))
    this.placed = { plugin, input: inputs[0], result: shown }
    return boxes
  }

  /** 呈現方式或推桿改變時，先畫出來才量得到高度。 */
  #draw(boxes: Record<string, Box>, picked: Picked) {
    const forms = Object.fromEntries(Object.entries(boxes).map(([id, { form }]) => [id, form]))
    const next = JSON.stringify([forms, picked])
    if (next === this.#drawn) return
    this.#drawn = next
    this.forms = forms
    this.#on.picked(picked)
    flushSync()
  }
}

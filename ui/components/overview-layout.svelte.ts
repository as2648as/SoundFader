import { flushSync } from 'svelte'
import type { Box, Fader, Form, Input, Json, LayoutPlugin, Look, OptionValue, Result, Section, Size } from '../layout-plugins/api.ts'
import { isInSection, prepare, runArrange, settle, TooSlow, type ContentOf, type Picked } from '../layout/arranging.ts'
import { FALLBACK_LAYOUT, fallbackOptions } from '../layout/fallback.ts'
import { sizesOf } from '../layout/group-size.ts'
import { Glide } from './glide.ts'
import { fitTitles } from './panel-layout.ts'

const GAP = 10

/** 要排列的內容，由畫面整理。 */
export interface Wanted {
  plugin: LayoutPlugin
  /** 已經補上預設值。 */
  options: Record<string, OptionValue>
  /** 隱藏的群組與備用的排法用哪一種呈現方式。 */
  form: Look['form']
  shared: Json
  contentOf: ContentOf
  groups: {
    id: string
    hidden: boolean
    folded: boolean
    foldable: boolean
    faders: Fader[]
    data: Json
  }[]
  /** 排法要自己放按鈕區時，它需要的大小；每次量測都不同。沒有按鈕時是 null。 */
  padsSize: () => Size | null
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
 * 只算位置的排法的排列流程：先挑選推桿，再決定寬度與呈現方式，依此畫出來並量出高度，最後放到定位。
 * 寬度不受高度影響，所以固定算兩次就會完成，不會反覆重算。
 */
export class OverviewLayout {
  /** 各群組要用哪一種方式畫。 */
  forms = $state.raw<Record<string, Form>>({})
  guides = $state.raw<Result['guides']>()
  /** 目前不能移動與縮放的原因。 */
  locked = $state.raw<Result['locked']>()
  /** 區塊的外框，以及裡面有哪些群組。 */
  sections = $state.raw<(Section & { groups: string[] })[]>([])
  /** 畫在空著的地方的說明。 */
  note = $state.raw<Result['note']>()
  /** 排法放按鈕區的位置。 */
  pads = $state.raw<Result['pads']>()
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
    { plugin: chosen, options, form, shared: saved, contentOf, groups, padsSize }: Wanted,
    view: HTMLElement,
    cards: HTMLElement,
    elements: Map<string, HTMLElement>,
  ): Record<string, Box> {
    const area = { width: view.clientWidth, height: view.clientHeight }
    const pads = chosen.pads === 'own' ? padsSize() : null
    const part = (plugin: LayoutPlugin, options: Wanted['options'], isHidden: boolean) => ({
      plugin,
      ...prepare(
        plugin,
        {
          area,
          gap: GAP,
          options,
          groups: groups
            .filter(({ hidden }) => hidden === isHidden)
            .map(({ id, folded, foldable, faders, data }) => ({ id, folded, foldable, faders, data: plugin === chosen ? data : null })),
          shared: plugin === chosen && !isHidden ? saved : null,
          pads: plugin === chosen && !isHidden ? pads : null,
        },
        contentOf,
      ),
    })
    // 編輯時列出的隱藏群組不交給排法，固定接在最後面
    const parts = [part(plugin, plugin === chosen ? options : fallbackOptions(form), false), part(FALLBACK_LAYOUT, fallbackOptions(form), true)]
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
    fitTitles(view)
    const inputs = parts.map(({ input, contents }) => ({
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
    const bottom = hidden.height > 0 ? top + hidden.height : shown.height
    // 改用備用的排法時，按鈕區放在最下面
    this.pads = plugin === chosen ? shown.pads : (pads ?? undefined) && { ...pads!, x: 0, y: bottom > 0 ? bottom + GAP : 0, width: area.width }
    cards.style.height = `${Math.max(bottom, this.pads ? this.pads.y + this.pads.height : 0)}px`
    this.guides = shown.guides
    this.locked = shown.locked
    this.sections = (shown.sections ?? []).map((section) => ({
      ...section,
      groups: Object.keys(shown.boxes).filter((id) => isInSection(shown.boxes[id], section)),
    }))
    this.note = shown.note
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

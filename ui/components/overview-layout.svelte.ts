import { flushSync } from 'svelte'
import type { Box, Fader, Form, Group, Input, Json, LayoutPlugin, Look, OptionValue, Result, Section, Size } from '../layout-plugins/api.ts'
import { isInSection, prepare, runArrange, settle, TooSlow, type ContentOf, type Picked } from '../layout/arranging.ts'
import { FALLBACK_LAYOUT, fallbackOptions } from '../layout/fallback.ts'
import { sizesOf, type Content } from '../layout/group-size.ts'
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
  new Map([...cards.querySelectorAll<HTMLElement>(':scope > [data-card]')].map((card) => [card.dataset.card!, card]))

/**
 * 卡片的代號。有副本時由副本沿用群組的代號：折疊的卡片在同一個位置變成副本時，元素與焦點都不變，
 * 展開的那一張才是新出現的。
 */
export const cardKeys = (id: string, copies: Result['copies'] | Record<string, Form> = {}) =>
  Object.hasOwn(copies, id) ? { main: `${id} open`, copy: id } : { main: id, copy: null }

/** 每張卡片的位置。 */
const keyed = ({ boxes, copies = {} }: Pick<Result, 'boxes' | 'copies'>): Record<string, Box> => ({
  ...copies,
  ...Object.fromEntries(Object.entries(boxes).map(([id, box]) => [cardKeys(id, copies).main, box])),
})

/**
 * 只算位置的排法的排列流程：先挑選推桿，再決定寬度與呈現方式，依此畫出來並量出高度，最後放到定位。
 * 寬度不受高度影響，所以固定算兩次就會完成，不會反覆重算。
 */
export class OverviewLayout {
  /** 各群組要用哪一種方式畫。 */
  forms = $state.raw<Record<string, Form>>({})
  /** 哪些群組另外放一份折疊後的樣子，以及用哪一種方式畫。 */
  copies = $state.raw<Record<string, Form>>({})
  guides = $state.raw<Result['guides']>()
  /** 目前不能移動與縮放的原因。 */
  locked = $state.raw<Result['locked']>()
  /** 區塊的外框，以及裡面有哪些卡片。 */
  sections = $state.raw<(Section & { cards: string[] })[]>([])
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

  /** `dragged` 是正跟著滑鼠移動的卡片，不播放動畫。 */
  update(cards: HTMLElement, animated: boolean, dragged?: string) {
    const view = cards.parentElement
    // 視窗縮到最小時沒有大小
    if (!view?.clientWidth) return
    const before = animated ? this.#glide.before(cards, cardsIn(cards)) : null
    this.#glide.stop()
    cards.toggleAttribute('data-animated', before !== null)
    const wanted = this.#wanted()
    const boxes = this.#attempt(wanted, view, cards)
    this.#glide.play(before, cardsIn(cards), boxes, dragged)
  }

  #attempt(wanted: Wanted, view: HTMLElement, cards: HTMLElement) {
    const { plugin } = wanted
    if (!this.#slow.has(plugin.id)) {
      try {
        return this.#place(plugin, wanted, view, cards)
      } catch (error) {
        if (error instanceof TooSlow) this.#slow.add(plugin.id)
        this.#report(plugin, error)
      } finally {
        this.#on.ran(plugin)
      }
    }
    return this.#place(FALLBACK_LAYOUT, wanted, view, cards)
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
    const { copies = {} } = firsts[0]

    this.#draw(wanted, copies, picked)
    const elements = cardsIn(cards)
    for (const [key, { width }] of Object.entries(keyed({ boxes: wanted, copies }))) {
      const card = elements.get(key)!
      card.style.width = `${width}px`
      card.style.removeProperty('height')
      card.removeAttribute('data-short')
    }
    fitTitles(view)
    const inputs = parts.map(({ input, contents }) => ({
      ...input,
      groups: input.groups.map((group) => {
        const { id, forms, foldedForms } = group
        const { main, copy } = cardKeys(id, copies)
        const measured = (form: Form, content: Content, key: string) => ({ [form]: sizesOf(form, content, elements.get(key)!.offsetHeight) })
        return {
          ...group,
          forms: { ...forms, ...measured(wanted[id].form, contents.get(id)!, main) },
          ...(copy && { foldedForms: { ...foldedForms, ...measured(copies[id].form, contentOf(id, undefined, true), copy) } }),
        }
      }),
    }))
    const [shown, hidden] = parts.map(({ plugin }, index) => settle(plugin, inputs[index], firsts[index]))

    const boxes = { ...shown.boxes }
    const top = shown.height > 0 ? shown.height + GAP : 0
    for (const [id, box] of Object.entries(hidden.boxes)) boxes[id] = { ...box, y: box.y + top }
    const placed = keyed({ boxes, copies: shown.copies })
    const put = (key: string, { x, y, height, form }: Box, forms: Group['forms']) => {
      const card = elements.get(key)!
      Object.assign(card.style, { left: `${x}px`, top: `${y}px`, height: `${height}px` })
      card.toggleAttribute('data-short', height < forms[form]!.natural.height)
    }
    for (const { id, forms, foldedForms } of inputs.flatMap(({ groups }) => groups)) {
      const { main, copy } = cardKeys(id, copies)
      put(main, boxes[id], forms)
      if (copy) put(copy, placed[copy], foldedForms!)
    }
    const bottom = hidden.height > 0 ? top + hidden.height : shown.height
    // 改用備用的排法時，按鈕區放在最下面
    this.pads = plugin === chosen ? shown.pads : (pads ?? undefined) && { ...pads!, x: 0, y: bottom > 0 ? bottom + GAP : 0, width: area.width }
    cards.style.height = `${Math.max(bottom, this.pads ? this.pads.y + this.pads.height : 0)}px`
    this.guides = shown.guides
    this.locked = shown.locked
    this.sections = (shown.sections ?? []).map((section) => ({
      ...section,
      cards: Object.keys(placed).filter((key) => isInSection(placed[key], section)),
    }))
    this.note = shown.note
    this.placed = { plugin, input: inputs[0], result: shown }
    return placed
  }

  /** 呈現方式或推桿改變時，先畫出來才量得到高度。 */
  #draw(boxes: Record<string, Box>, copies: Record<string, Box>, picked: Picked) {
    const formsOf = (all: Record<string, Box>) => Object.fromEntries(Object.entries(all).map(([id, { form }]) => [id, form]))
    const forms = formsOf(boxes)
    const next = JSON.stringify([forms, formsOf(copies), picked])
    if (next === this.#drawn) return
    this.#drawn = next
    this.forms = forms
    this.copies = formsOf(copies)
    this.#on.picked(picked)
    flushSync()
  }
}

/** 樣式的合格測試。在瀏覽器裡執行，內建與外部的樣式都要通過；由 scripts/check-styles.ts 啟動。 */
import { flushSync } from 'svelte'
import { shapeOf } from '../../components/fader/channel.ts'
import { styleWith } from '../../components/fader/fallback.ts'
import { LOCALES, locale } from '../../i18n/index.svelte.ts'
import { Scale } from '../../layout/fader.ts'
import { MeterBoard } from '../../state/meters.ts'
import type { ChannelView } from '../../state/view.ts'
import type { FaderStyleProps, Option, OptionValue, Place, ReadyStyle } from '../api.ts'
import type { Scene } from './page.ts'

/** 和 Stage.svelte 的 --title-column 相同。 */
const TITLE_WIDTH = 70
const USUAL_DB = -20
const OVERLOAD_DB = 3
const FRAME_MS = 33

const CHANNEL: Omit<ChannelView, 'style' | 'styleOptions'> = {
  id: '',
  isMaster: false,
  title: 'Music',
  icon: { kind: 'builtin', name: 'music' },
  iconIsDefault: false,
  titleStyle: 'text',
  color: '#35e0c2',
  db: -6,
  levelNote: '',
  maxDb: 12,
  scale: new Scale(12),
  lanes: [0, 1],
  muted: false,
  soloed: false,
  silent: false,
  enabled: true,
  operable: true,
  idle: false,
  pending: false,
  missing: null,
  hidden: false,
  locked: false,
  aiMark: null,
}

const LONG_TITLES = {
  'zh-TW': '客廳那台很久以前買的藍牙喇叭與它的低音喇叭',
  'zh-CN': '客厅那台很久以前买的蓝牙音箱与它的低音音箱',
  ja: 'リビングに置いてあるとても古いブルートゥーススピーカー',
  en: 'The very old Bluetooth speaker in the living room and its subwoofer',
}

const PLACES: { horizontal: boolean; place: Place; name: string }[] = [
  { horizontal: false, place: 'single', name: '單一輸出直向' },
  { horizontal: true, place: 'single', name: '單一輸出橫向' },
  { horizontal: false, place: 'group', name: '總覽直向' },
  { horizontal: true, place: 'group', name: '總覽橫向' },
  { horizontal: false, place: 'folded', name: '折疊直向' },
  { horizontal: true, place: 'folded', name: '折疊橫向' },
  { horizontal: true, place: 'line', name: '更矮的一行' },
  { horizontal: true, place: 'compact', name: '精簡' },
]

/** 樣式有提供的形式才檢查，其他的由主程式補上。 */
const placesOf = (style: ReadyStyle) => PLACES.filter(({ place }) => (place === 'compact' ? style.compact : style.full))

/** 看得見的差別會反映在這些樣式上；canvas 與 SVG 的圖形另外比較。 */
const LOOKS = [
  ...['color', 'background-color', 'background-image', 'border-color', 'border-style', 'box-shadow', 'outline', 'opacity'],
  ...['filter', 'fill', 'stroke', 'stroke-dasharray', 'stroke-dashoffset', 'stroke-width', 'transform', 'rotate', 'translate', 'scale'],
  ...['display', 'visibility', 'font-weight', 'font-size', 'text-decoration-line', 'clip-path', 'mask-image', 'width', 'height'],
]
const DRAWN = ['d', 'points', 'r', 'x', 'y', 'width', 'height']

function looksOf(root: Element): string {
  const parts: string[] = []
  for (const element of root.querySelectorAll('*')) {
    for (const pseudo of [undefined, '::before', '::after']) {
      const style = getComputedStyle(element, pseudo)
      if (pseudo && style.content === 'none') continue
      parts.push(LOOKS.map((name) => style.getPropertyValue(name)).join(' '))
    }
    if (element instanceof HTMLCanvasElement) parts.push(element.toDataURL())
    if (element instanceof SVGElement) parts.push(...DRAWN.map((name) => element.getAttribute(name) ?? ''))
  }
  return parts.join('\n')
}

/** 每次只改一個選項，才不會因為組合太多而要等很久。 */
function optionSets(options: Option[] = []): { name: string; values: FaderStyleProps['options'] }[] {
  const usual = Object.fromEntries(options.map((option) => [option.id, option.default]))
  const valuesOf = (option: Option): OptionValue[] => {
    if (option.type === 'choice') return option.items.map(({ id }) => id)
    if (option.type === 'switch') return [true, false]
    return option.type === 'text' ? [''] : [option.min, option.max]
  }
  const others = options.flatMap((option) =>
    valuesOf(option)
      .filter((value) => value !== option.default)
      .map((value) => ({ name: `${option.id} 是 ${value}`, values: { ...usual, [option.id]: value } })),
  )
  return [{ name: '預設選項', values: usual }, ...others]
}

const nextFrame = () => new Promise((done) => requestAnimationFrame(done))
/** 主程式連續兩次量到相同的問題才回報。 */
async function judged() {
  for (let frame = 0; frame < 3; frame++) await nextFrame()
}

type Wanted = Pick<Scene, 'name'> &
  Partial<Scene> & { change?: Partial<ChannelView>; options?: FaderStyleProps['options']; size?: 'min' | 'natural' }

export class StyleChecks {
  readonly board = new MeterBoard()
  /** 由 Stage.svelte 畫出來。 */
  scenes = $state.raw<Scene[]>([])
  #failures = new Map<string, string[]>()
  #levels: Record<string, number> = {}
  #version = 0
  #now = 0
  #round = 0
  /** 被內容安全政策擋下的內容。 */
  #blocked: string[] = []

  constructor() {
    document.addEventListener('securitypolicyviolation', ({ violatedDirective }) => this.#blocked.push(violatedDirective))
  }

  onfail = (name: string, reason: unknown) => {
    this.#failures.set(name, [...(this.#failures.get(name) ?? []), reason instanceof Error ? String(reason) : `${reason}`])
  }

  // ---- 舞台 ----

  /** 畫出這些情況，等檢查完成。 */
  async #show(style: ReadyStyle, wanted: Wanted[], levels: Record<string, number> = {}) {
    this.#round++
    this.#failures.clear()
    const usual = optionSets(style.options)[0].values
    this.scenes = wanted.map(({ name, change, options = usual, size = 'natural', ...rest }) => {
      const key = `${this.#round} ${name}`
      const { horizontal = false, place = 'group' } = rest
      // 折疊的群組只剩總輸出
      const isMaster = place !== 'single' && place !== 'group'
      const channel = { ...CHANNEL, isMaster, ...change, id: key, style, styleOptions: options }
      const [width, height] = this.#sizeOf(style, channel, horizontal, place)[size]
      return { width, height, ...rest, name: key, channel, horizontal, place }
    })
    this.#levels = Object.fromEntries(wanted.map(({ name }) => [`${this.#round} ${name}`, levels[name] ?? USUAL_DB]))
    const columns = this.scenes.map(({ channel }) => ({ id: channel.id, channel: 0 }))
    this.board.setTable({ version: ++this.#version, columns })
    flushSync()
    this.move(0)
    await judged()
  }

  /** 更新一次電平；`change` 是和平常差多少 dB。 */
  move(change: number) {
    this.#now += FRAME_MS
    const frame = new DataView(new ArrayBuffer(4 + this.scenes.length * 4))
    frame.setUint32(0, this.#version, true)
    this.scenes.forEach(({ channel }, index) => frame.setFloat32(4 + index * 4, this.#levels[channel.id] + change, true))
    this.board.receive(frame.buffer, this.#now)
  }

  #sizeOf = (style: ReadyStyle, channel: ChannelView, horizontal: boolean, place: Place) =>
    place === 'compact' ? styleWith(style, 'compact').compact.size : styleWith(style, 'full').full.size(shapeOf(channel, { horizontal, place, fixed: null, titleWidth: horizontal ? TITLE_WIDTH : 0, soloSpace: true }))

  #body = (name: string) =>
    document.querySelector<HTMLElement>(`[data-scene="${CSS.escape(`${this.#round} ${name}`)}"] .body`)!

  clear() {
    this.scenes = []
    flushSync()
  }

  // ---- 檢查 ----

  /** 沒有回傳任何問題就是通過。 */
  readonly checks: { name: string; run: (style: ReadyStyle) => Promise<string[]> }[] = [
    { name: '每個位置與選項_必要的元素都看得到、夠大，不超出也不互相蓋住', run: (style) => this.#checkPlaces(style) },
    { name: '長名稱與四種語言_不超出', run: (style) => this.#checkTitles(style) },
    { name: '過載與靜音_每一種選項都看得出差別', run: (style) => this.#checkStates(style) },
    { name: '停用、沒有綁定、沒有靜音與改變方向_沒有錯誤', run: (style) => this.#checkChanges(style) },
    { name: '動畫_沒有使用 CSS 的無限動畫', run: (style) => this.#checkAnimations(style) },
    { name: '移除後_樣式表與元素都不留下', run: (style) => this.#checkRemoved(style) },
  ]

  /** 主程式檢查到的問題，以及畫面上量到的問題。 */
  #problems(where: string, names: string[]): string[] {
    const blocked = this.#blocked.splice(0).map((directive) => `${where}：被內容安全政策的 ${directive} 擋下，樣式要用 pnpm build:styles 建置`)
    const found = names.flatMap((name) => {
      const failures = this.#failures.get(`${this.#round} ${name}`) ?? []
      const reasons = failures.length > 0 ? failures : geometryProblems(this.#body(name))
      return reasons.map((reason) => `${where} ${name}：${reason}`)
    })
    return [...new Set(blocked), ...found]
  }

  async #checkPlaces(style: ReadyStyle) {
    const problems: string[] = []
    const scenes = placesOf(style).flatMap(({ name, ...place }) =>
      [false, true]
        // 折疊後只剩總輸出
        .filter((isMaster) => isMaster || place.place === 'single' || place.place === 'group')
        .flatMap((isMaster) =>
          (['natural', 'min'] as const).map((size) => ({
            name: `${name}${isMaster ? '總輸出' : ''} ${size}`,
            ...place,
            size,
            change: { isMaster },
          })),
        ),
    )
    for (const { name, values } of optionSets(style.options)) {
      await this.#show(style, scenes.map((scene) => ({ ...scene, options: values })))
      problems.push(...this.#problems(name, scenes.map((scene) => scene.name)))
    }
    return problems
  }

  async #checkTitles(style: ReadyStyle) {
    const problems: string[] = []
    const scenes: Wanted[] = placesOf(style).flatMap(({ name, ...place }) =>
      (['text', 'icon', 'both'] as const).flatMap((titleStyle) =>
        (['natural', 'min'] as const).map((size) => ({ name: `${name} ${titleStyle} ${size}`, ...place, size, change: { titleStyle } })),
      ),
    )
    const before = locale.current
    for (const language of LOCALES) {
      locale.current = language
      await this.#show(style, scenes.map((scene) => ({ ...scene, change: { ...scene.change, title: LONG_TITLES[language] } })))
      problems.push(...this.#problems(language, scenes.map(({ name }) => name)))
    }
    locale.current = before
    return problems
  }

  async #checkStates(style: ReadyStyle) {
    const problems: string[] = []
    for (const { name: options, values } of optionSets(style.options)) {
      for (const { name: where, ...place } of placesOf(style).filter(({ place }) => place === 'group' || place === 'compact')) {
        const common = { ...place, options: values }
        await this.#show(
          style,
          [
            { name: '平常', ...common },
            { name: '過載', ...common },
            { name: '靜音', ...common, change: { muted: true, silent: true } },
            { name: '獨奏', ...common, change: { soloed: true } },
          ],
          { 過載: OVERLOAD_DB },
        )
        const usual = looksOf(this.#body('平常'))
        // 過載與獨奏在精簡形式由排法標示
        for (const state of place.place === 'compact' ? ['靜音'] : ['過載', '靜音', ...(style.solo === 'button' ? ['獨奏'] : [])]) {
          if (looksOf(this.#body(state)) === usual) problems.push(`${options} ${where}：${state}和平常看起來一樣`)
        }
        problems.push(...this.#problems(`${options} ${where}`, ['平常', '過載', '靜音', '獨奏']))
      }
    }
    return problems
  }

  async #checkChanges(style: ReadyStyle) {
    const states: [string, Partial<ChannelView>][] = [
      ['停用', { enabled: false, missing: 'removed' }],
      ['還沒有音量', { db: null }],
      ['沒有綁定', { missing: 'unlinked', enabled: false, db: null }],
      ['沒有靜音', { muted: null }],
      ['沒有執行', { idle: true }],
      ['有上限', { maxDb: 0 }],
      ['多聲道', { lanes: [0, 1, 2, 3, 4, 5, 6, 7] }],
    ]
    const scenes = placesOf(style).flatMap(({ name, ...place }) => states.map(([state, change]) => ({ name: `${name} ${state}`, ...place, change })))
    await this.#show(style, scenes)
    const problems = this.#problems('', scenes.map(({ name }) => name))
    if (!style.full) return problems
    // 換方向時主程式不會重新建立元件
    await this.#show(style, [{ name: '換方向', change: { isMaster: true } }])
    const [scene] = this.scenes
    for (const horizontal of [true, false]) {
      const [width, height] = this.#sizeOf(style, scene.channel, horizontal, 'group').natural
      this.scenes = [{ ...scene, horizontal, width, height }]
      flushSync()
      this.move(0)
      await judged()
      problems.push(...this.#problems(horizontal ? '改成橫向' : '改回直向', ['換方向']))
    }
    return problems
  }

  async #checkAnimations(style: ReadyStyle) {
    const problems: string[] = []
    const LOUD = {}
    const states = [{ muted: true, silent: true }, { soloed: true }, LOUD]
    const places = placesOf(style).filter(({ place }) => place === 'group' || place === 'compact')
    const scenes = places.flatMap(({ name, ...place }) => states.map((change, index) => ({ scene: `${name} ${index}`, place, change })))
    for (const { name, values } of optionSets(style.options)) {
      await this.#show(
        style,
        scenes.map(({ scene, place, change }) => ({ name: scene, ...place, options: values, change })),
        Object.fromEntries(scenes.filter(({ change }) => change === LOUD).map(({ scene }) => [scene, OVERLOAD_DB])),
      )
      const isEndless = (animation: Animation) => animation.effect?.getComputedTiming().iterations === Infinity
      const endless = scenes.some(({ scene }) => this.#body(scene).getAnimations({ subtree: true }).some(isEndless))
      if (endless) problems.push(`${name}：使用了 CSS 的無限動畫，改用 meter.animate`)
    }
    return problems
  }

  async #checkRemoved(style: ReadyStyle) {
    this.clear()
    const before = document.adoptedStyleSheets.length
    const heads = document.head.childElementCount
    const { horizontal, place } = placesOf(style)[0]
    await this.#show(style, [{ name: '一支', horizontal, place }, { name: '兩支', horizontal, place }])
    this.clear()
    const problems: string[] = []
    if (document.adoptedStyleSheets.length !== before) problems.push('移除後樣式表還在')
    if (document.head.childElementCount !== heads) problems.push('在 <head> 加了元素')
    return problems
  }

  // ---- 由外面量測的部分 ----

  /** 準備量測更新音量時的工作；之後呼叫 {@link move}。 */
  async prepareMeters(style: ReadyStyle, name: string) {
    const { values } = optionSets(style.options).find((set) => set.name === name)!
    await this.#show(
      style,
      placesOf(style).filter(({ place }) => place !== 'folded' && place !== 'line').flatMap(({ name, ...place }) => [
        { name, ...place, options: values },
        { name: `${name}靜音`, ...place, options: values, change: { muted: true, silent: true } },
        { name: `${name}總輸出`, ...place, options: values, change: { isMaster: true, lanes: [0, 1, 2, 3] } },
      ]),
    )
  }

  optionNames = (style: ReadyStyle) => optionSets(style.options).map(({ name }) => name)

  /** 系統關閉動畫、音量也沒有改變時，畫面不能有任何變化。 */
  async checkStill(style: ReadyStyle): Promise<string[]> {
    const problems: string[] = []
    for (const name of this.optionNames(style)) {
      await this.prepareMeters(style, name)
      const stage = document.querySelector('.stage')!
      let changes = 0
      const observer = new MutationObserver((records) => (changes += records.length))
      observer.observe(stage, { attributes: true, childList: true, characterData: true, subtree: true })
      for (let frame = 0; frame < 5; frame++) {
        this.move(0)
        await nextFrame()
      }
      if (changes + observer.takeRecords().length > 0) problems.push(`${name}：系統關閉動畫後仍持續變化，持續的效果要用 meter.animate`)
      observer.disconnect()
      const moving = [...stage.querySelectorAll('.body *')].some((element) =>
        getComputedStyle(element)
          .transitionDuration.split(',')
          .some((duration) => parseFloat(duration) > 0),
      )
      if (moving) problems.push(`${name}：系統關閉動畫後仍有 CSS 轉場`)
    }
    return problems
  }
}

/** 必要的元素有沒有超出推桿、互相重疊，或被別的東西蓋住而按不到。 */
function geometryProblems(body: HTMLElement): string[] {
  const root = body.firstElementChild
  if (!root) return ['沒有畫出任何東西']
  const box = body.getBoundingClientRect()
  const names: [string, string][] = [
    ['名稱', '[data-title]'],
    ['數值', '[data-level-input]'],
    ['操作區', '[role=slider]'],
    ['靜音', '[aria-pressed]'],
    ['獨奏', '[aria-pressed] ~ [aria-pressed]'],
  ]
  const problems: string[] = []
  const placed: { name: string; rect: DOMRect }[] = []
  for (const [name, selector] of names) {
    const element = body.querySelector<HTMLElement>(selector)
    const rect = element?.getBoundingClientRect()
    if (!element || !rect || rect.width === 0) continue
    const over = Math.max(box.left - rect.left, rect.right - box.right, box.top - rect.top, rect.bottom - box.bottom)
    if (over > 1) problems.push(`${name}超出 ${Math.round(over)}px`)
    const other = placed.find(
      ({ rect: one }) => rect.left < one.right - 1 && one.left < rect.right - 1 && rect.top < one.bottom - 1 && one.top < rect.bottom - 1,
    )
    if (other) problems.push(`${name}和${other.name}重疊`)
    placed.push({ name, rect })
    element.scrollIntoView({ block: 'nearest' })
    const { left, top, width, height } = element.getBoundingClientRect()
    const hit = document.elementFromPoint(left + width / 2, top + height / 2)
    if (hit && !element.contains(hit) && !(element as HTMLButtonElement).disabled) problems.push(`${name}被別的元素蓋住`)
  }
  return problems
}

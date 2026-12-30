/** 假核心的按鈕功能：規則只做到畫面與測試需要的程度，判斷以核心為準。 */
import { ApiError, type Fn, type Item, type Pad, type Path, type Problem } from '../api.ts'
import { childrenOf } from '../pad-rules.ts'

/** 一支推桿、選項或開關要改成的值。 */
export interface Goal {
  db?: number | '-inf'
  mute?: boolean
  item?: string | null
  on?: boolean
}
export type Plan = Map<string, Goal>

/** 功能需要從假核心取得的東西。 */
export interface World {
  /** 核心的時鐘，單位毫秒。 */
  now: () => number
  later: (ms: number, run: () => void) => ReturnType<typeof setTimeout>
  /** 目前的值；不存在或不能操作時是 null。 */
  current: (id: string) => Goal | null
  /** 每一項最後要變成什麼，後面的蓋過前面的。 */
  plan: (items: readonly Item[]) => Plan
  assign: (plan: Plan) => void
  isMissing: (item: Item) => boolean
  isRiskyOption: (id: string) => boolean
  command: (id: string) => { risky: boolean; hold: boolean; enabled: boolean } | undefined
  run: (command: string) => void
}

type Needs = Pad['needs']
const NOTHING: Needs = { person: false, hold: false, confirm: false, menu: false }
const either = (a: Needs, b: Needs): Needs => ({
  person: a.person || b.person,
  hold: a.hold || b.hold,
  confirm: a.confirm || b.confirm,
  menu: a.menu || b.menu,
})

const only = (goal: Goal, keys: readonly string[]): Goal => Object.fromEntries(Object.entries(goal).filter(([key]) => keys.includes(key)))

/** 一個功能與它進行到哪裡。 */
class Part {
  readonly fn: Fn
  readonly path: Path
  readonly inside: Part[]
  readonly #world: World
  /** 疊上的改變，以及原本的值。 */
  #layer: { from: Plan; to: Plan } | null = null
  /** 正在等到什麼時候。 */
  ends: number | null = null
  #timer: ReturnType<typeof setTimeout> | undefined
  /** 做到第幾步，以及那一步開始了沒有。 */
  #step: number | null = null
  #isBegun = false
  isOpen = false
  #last: number | null = null

  constructor(fn: Fn, world: World, path: Path = []) {
    this.fn = fn
    this.path = path
    this.#world = world
    this.inside = childrenOf(fn).map((child, index) => new Part(child, world, [...path, index]))
  }

  get all(): Part[] {
    return [this, ...this.inside.flatMap((part) => part.all)]
  }

  /** 還沒做完：正在等時間，或等人從選單選。 */
  get isBusy(): boolean {
    return this.ends !== null || this.#step !== null || this.isOpen || (this.fn.type === 'choose' && this.inside.some((part) => part.isBusy))
  }

  get isStarted(): boolean {
    return this.isBusy || this.#layer !== null || this.inside.some((part) => part.isStarted)
  }

  get canLight(): boolean {
    if (this.fn.type === 'command') return this.#world.command(this.fn.command)?.hold === true
    return this.fn.type === 'set' ? this.fn.until !== 'stay' && this.fn.items.length > 0 : this.inside.some((part) => part.canLight)
  }

  get lamp(): Pad['lamp'] {
    if (this.isBusy) return 'on'
    if (!this.canLight) return 'none'
    if (this.fn.type === 'set') {
      if (!this.#layer) return this.fn.until === 'press' && this.matches ? 'on' : 'off'
      const [total, same] = this.#count(this.#layer.to)
      return same === 0 ? 'off' : same === total ? 'on' : 'half'
    }
    if (this.fn.type === 'choose') return this.inside.find((part) => part.isStarted)?.lamp ?? 'off'
    const lamps = this.inside.filter((part) => part.canLight).map((part) => part.lamp)
    if (lamps.every((lamp) => lamp === 'on')) return 'on'
    return this.isStarted && lamps.some((lamp) => lamp !== 'off') ? 'half' : 'off'
  }

  /** 按下時是結束。 */
  get isOn() {
    return this.isBusy || this.lamp === 'on' || this.lamp === 'half'
  }

  /** 內容和目前相同；增減沒有固定的結果，無法比較。 */
  get matches(): boolean {
    if (this.fn.type !== 'set' || this.fn.items.some((item) => 'by' in item)) return false
    const [total, same] = this.#count(this.#world.plan(this.fn.items))
    return total > 0 && total === same
  }

  #count(plan: Plan): [total: number, same: number] {
    let [total, same] = [0, 0]
    for (const [id, goal] of plan) {
      const current = this.#world.current(id)
      if (!current) continue
      for (const key of Object.keys(goal) as (keyof Goal)[]) {
        total++
        if (current[key] === goal[key]) same++
      }
    }
    return [total, same]
  }

  get mutes(): boolean {
    if (this.fn.type !== 'set') return this.inside.some((part) => part.mutes)
    const isLit = this.lamp === 'on' || this.lamp === 'half'
    return isLit && this.fn.items.some((item) => 'mute' in item && item.mute === true)
  }

  /** 多選一目前是第幾個；有好幾個相符時用最後選的。 */
  get current(): number | null {
    const fits = this.inside.flatMap((part, index) => (part.isStarted || part.matches ? [index] : []))
    return this.#last !== null && fits.includes(this.#last) ? this.#last : (fits[0] ?? null)
  }

  get #next() {
    return ((this.current ?? this.#last ?? -1) + 1) % this.inside.length
  }

  // ---- 按下需要什麼 ----

  get needs(): Needs {
    const { fn } = this
    const command = fn.type === 'command' ? this.#world.command(fn.command) : undefined
    const isRisky = command?.risky || (fn.type === 'set' && fn.items.some((item) => 'option' in item && this.#world.isRiskyOption(item.option)))
    const confirm = fn.confirm === true || isRisky === true
    const own: Needs = {
      confirm,
      person: confirm,
      hold: command?.hold === true || (fn.type === 'set' && fn.until === 'release'),
      menu: fn.type === 'choose' && !fn.next,
    }
    if (fn.type === 'choose') return fn.next ? either(own, this.inside[this.#next].needs) : own
    if (fn.type !== 'sequence') return own
    const stop = this.inside.findIndex((part) => part.all.some(({ fn: { type } }) => type === 'wait'))
    const soon = stop < 0 ? this.inside : this.inside.slice(0, stop + 1)
    return soon.reduce((sum, part) => either(sum, part.needs), own)
  }

  get problems(): Problem[] {
    const { fn, path } = this
    const missing: Problem[] = []
    if (fn.type === 'set') {
      fn.items.forEach((item, index) => this.#world.isMissing(item) && missing.push({ at: path, item: index, reason: 'missing' }))
    }
    if (fn.type === 'command' && !this.#world.command(fn.command)) missing.push({ at: path, item: null, reason: 'missing' })
    const wait = fn.type === 'sequence' ? this.inside.findIndex((part) => part.all.some(({ fn: { type } }) => type === 'wait')) : -1
    // 時間到的時候沒有人在場
    const stuck = wait < 0 ? [] : this.inside.slice(wait + 1).flatMap(({ needs, path: at }): Problem[] => {
      const reason = needs.confirm ? 'confirm' : needs.hold ? 'hold' : needs.menu ? 'menu' : null
      return reason ? [{ at, item: null, reason }] : []
    })
    return [...missing, ...stuck, ...this.inside.flatMap((part) => part.problems)]
  }

  // ---- 開始、放開、結束 ----

  start() {
    const { fn } = this
    switch (fn.type) {
      case 'set': {
        const to = this.#world.plan(fn.items)
        if (fn.until !== 'stay') {
          const from: Plan = new Map()
          for (const [id, goal] of to) {
            const current = this.#world.current(id)
            if (current) from.set(id, only(current, Object.keys(goal)))
          }
          this.#layer = { from, to }
        }
        return this.#world.assign(to)
      }
      case 'wait':
        this.ends = this.#world.now() + fn.seconds * 1000
        return
      case 'command':
        return this.#world.run(fn.command)
      case 'choose':
        if (fn.next) this.pick(this.#next)
        else this.isOpen = true
        return
      case 'sequence':
        this.#step = 0
        this.#isBegun = false
        return this.go()
    }
  }

  /** 由上到下；碰到還沒做完的就停在那裡。 */
  go() {
    for (const part of this.inside) part.go()
    while (this.#step !== null) {
      const part = this.inside[this.#step]
      if (!part) {
        this.#step = null
        return
      }
      if (!this.#isBegun) {
        this.#isBegun = true
        part.start()
      }
      if (part.isBusy) return
      this.#step++
      this.#isBegun = false
    }
  }

  /** 換到另一個時，先結束進行中的那一個。 */
  pick(index: number) {
    const chosen = this.inside[index]
    this.isOpen = false
    for (const part of this.inside) if (part !== chosen && part.isStarted) part.end()
    this.#last = index
    if (chosen.isOn) chosen.end()
    else chosen.start()
  }

  release() {
    if (this.fn.type === 'set' && this.fn.until === 'release') this.#restore()
    for (const part of this.inside) part.release()
  }

  /** 時間到了才繼續；重新安排時取消原本的。 */
  schedule(done: () => void) {
    clearTimeout(this.#timer)
    if (this.ends === null) return
    this.#timer = this.#world.later(this.ends - this.#world.now(), () => {
      this.ends = null
      done()
    })
  }

  end() {
    const { fn } = this
    if (fn.type === 'set') {
      if (this.#layer) this.#restore()
      // 不是由它開始的，沒有原本的值，只把靜音與開關變成相反
      else if (this.lamp === 'on') {
        const goals = [...this.#world.plan(fn.items)].map(([id, { mute, on }]): [string, Goal] => [
          id,
          { ...(mute !== undefined && { mute: !mute }), ...(on !== undefined && { on: !on }) },
        ])
        this.#world.assign(new Map(goals))
      }
      return
    }
    const wasStarted = this.isStarted
    this.ends = this.#step = null
    this.isOpen = false
    for (const part of this.inside.toReversed()) if (wasStarted ? part.isStarted : part.isOn) part.end()
  }

  #restore() {
    const layer = this.#layer
    this.#layer = null
    if (!layer) return
    const kept: Plan = new Map()
    for (const [id, goal] of layer.from) {
      const [current, applied] = [this.#world.current(id), layer.to.get(id)!]
      // 使用者自己動過的部分不還原
      kept.set(id, only(goal, (Object.keys(goal) as (keyof Goal)[]).filter((key) => current?.[key] === applied[key])))
    }
    this.#world.assign(kept)
  }
}

/** 一顆按鈕接上的功能。 */
export class Runner {
  readonly fn: Fn
  readonly #root: Part
  readonly #world: World

  constructor(fn: Fn, world: World) {
    this.fn = structuredClone(fn)
    this.#root = new Part(this.fn, world)
    this.#world = world
  }

  get #open() {
    return this.#root.all.find((part) => part.isOpen)
  }

  get state(): Pick<Pad, 'lamp' | 'mutes' | 'current' | 'menu' | 'wait' | 'enabled' | 'needs' | 'problems'> {
    const root = this.#root
    const { problems } = root
    const waiting = root.all.find((part) => part.ends !== null)
    return {
      lamp: root.lamp,
      mutes: root.mutes,
      current: (this.#open ?? root).current,
      menu: this.#open?.path ?? null,
      wait: waiting?.fn.type === 'wait' ? { ends: waiting.ends!, seconds: waiting.fn.seconds } : null,
      enabled: root.isOn || (problems.every(({ reason }) => reason === 'missing') && this.#canStart),
      needs: root.isOn ? NOTHING : root.needs,
      problems,
    }
  }

  /** 至少有一部分現在可以執行，或沒有內容。 */
  get #canStart() {
    const ready = this.#root.all.flatMap(({ fn }) => {
      if (fn.type === 'command') return [this.#world.command(fn.command)?.enabled === true]
      return fn.type === 'set' ? [...this.#world.plan(fn.items).keys()].map((id) => this.#world.current(id) !== null) : []
    })
    const isEmpty = this.#root.all.every(({ fn }) => fn.type !== 'command' && (fn.type !== 'set' || fn.items.length === 0))
    return isEmpty || ready.includes(true)
  }

  /** `at` 是選單的項目。`confirm` 回傳 false 時還要再按一次。 */
  press(at: Path | undefined, confirm: () => boolean): 'done' | 'confirm' | 'menu' {
    const root = this.#root
    const owner = at?.length ? root.all.find(({ path }) => JSON.stringify(path) === JSON.stringify(at.slice(0, -1))) : undefined
    const part = at?.length ? owner?.inside[at.at(-1)!] : root
    if (!part || (owner && owner.fn.type !== 'choose')) throw new ApiError('invalidParams', JSON.stringify(at))
    if (!part.isOn) {
      if (part.problems.some(({ reason }) => reason !== 'missing')) throw new ApiError('unsupported', JSON.stringify(part.path))
      if (part.needs.confirm && !confirm()) return 'confirm'
    }
    if (owner) owner.pick(at!.at(-1)!)
    else if (part.isOn) part.end()
    else part.start()
    this.#advance()
    return this.#open ? 'menu' : 'done'
  }

  release() {
    this.#root.release()
  }

  /** 選單關掉而沒有選。 */
  close() {
    if (!this.#open) return
    this.#root.end()
    this.#advance()
  }

  /** 修改或刪除按鈕時先結束。 */
  end() {
    if (this.#root.isStarted) this.#root.end()
    this.#advance()
  }

  #advance() {
    this.#root.go()
    for (const part of this.#root.all) part.schedule(() => this.#advance())
  }
}

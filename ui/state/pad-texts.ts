/** 功能用一句話怎麼說：側欄的清單、按鈕的目前功能與再按一次的提示共用。 */
import { locale, t } from '../i18n/index.svelte.ts'
import { MASTERS, type Change, type Fader, type Fn, type Group, type Item, type Option, type Say, type Snapshot, type Target } from './api.ts'
import { fadersOf, LEVEL_RANGE } from './pad-rules.ts'
import { groupOf } from './master.ts'

export interface TextSource {
  data: () => Snapshot
  say: (say: Say) => string
  channelName: (fader: Fader) => string
  groupName: (group: Group) => string
}

const signed = (value: number) => (value > 0 ? '+' : value < 0 ? '−' : '') + Math.abs(value)

/** 標點依語言。 */
const mark = (east: string, west: string) => (locale.current === 'en' ? west : east)
const list = (parts: readonly (string | false)[]) => parts.filter(Boolean).join(mark('、', ', '))

const levelOf = (db: NonNullable<Change['db']>) => (db === '-inf' || db <= LEVEL_RANGE.db[0] ? '−∞' : signed(db))

const UNITS = [
  [3600, 'unit.hour'],
  [60, 'unit.minute'],
  [1, 'unit.second'],
] as const

/** 用除得盡的最大單位。 */
export const unitOf = (seconds: number) => UNITS.find(([size]) => seconds % size === 0)!

/** 還剩多久，寫成 `m:ss` 或 `h:mm:ss`。 */
export function timeLeft(ms: number): string {
  const seconds = Math.max(0, Math.ceil(ms / 1000))
  const [hours, minutes, rest] = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
  const two = (value: number) => String(value).padStart(2, '0')
  return hours > 0 ? `${hours}:${two(minutes)}:${two(rest)}` : `${minutes}:${two(rest)}`
}

export class PadTexts {
  readonly #from: TextSource

  constructor(from: TextSource) {
    this.#from = from
  }

  fader = (fader: Fader): string => {
    const { channelName, groupName, data } = this.#from
    const name = t('name.fader', { fader: channelName(fader), group: groupName(data().groups[fader.group]) })
    return fader.hidden ? t('hiddenName', { name }) : name
  }

  target = (target: Target): string => {
    const { data, say, channelName } = this.#from
    const { faders, sources } = data()
    const found = fadersOf(target, faders)
    if ('faders' in target) return list(found.map(this.fader)) || t('target.missing')
    if (target.kind === MASTERS) return t('target.masters')
    // 可以接到輸出的來源，名稱不帶聲道
    const source = sources.find(({ id }) => id === target.kind)
    if (!source && found.length === 0) return t('target.missing')
    return t('target.source', { source: source ? say(source.name) : channelName({ ...found[0], name: null }) })
  }

  /** 同名的選項很多，例如每個輸出各有一個，所以加上屬於誰。 */
  option = (option: Option): string => {
    const { data, say, channelName, groupName } = this.#from
    const owners = option.targets.map((id) => {
      const group = groupOf(data(), id)
      return group ? groupName(group) : data().faders[id] ? channelName(data().faders[id]) : ''
    })
    const name = say(option.name)
    const known = [...new Set(owners.filter(Boolean))]
    return known.length > 0 ? `${name} · ${list(known)}` : name
  }

  /** 一項內容是誰。 */
  itemName = (item: Item): string => {
    const { options, switches } = this.#from.data()
    if ('option' in item) return options[item.option] ? this.option(options[item.option]) : t('target.missing')
    if ('switch' in item) return switches[item.switch] ? this.#from.say(switches[item.switch].name) : t('target.missing')
    return this.target(item)
  }

  /** 一項內容變成什麼。 */
  itemValue = (item: Item): string => {
    if ('option' in item) {
      const found = this.#from.data().options[item.option]?.items.find(({ id }) => id === item.item)
      return found ? this.#from.say(found.name) : t('target.missing')
    }
    if ('switch' in item) return t(item.on ? 'switchOn' : 'switchOff')
    const { db, by } = item
    return list([
      db !== undefined && `${levelOf(db)} dB`,
      by !== undefined && t(by < 0 ? 'valueLowered' : 'valueRaised', { db: Math.abs(by) }),
      this.#muteValue(item),
    ])
  }

  /** 同時設定音量時，解除靜音只是狀態的一部分。 */
  #muteValue = ({ db, mute }: Change) => mute !== undefined && t(mute ? 'mute' : db === undefined ? 'valueUnmuted' : 'valueNotMuted')

  /** 只調整一項時，直接寫出那一項要做什麼。 */
  #itemTitle(item: Item): string {
    if ('option' in item || 'switch' in item) {
      const { options, switches } = this.#from.data()
      const found = 'option' in item ? options[item.option] : switches[item.switch]
      return `${found ? this.#from.say(found.name) : t('target.missing')}${mark('：', ': ')}${this.itemValue(item)}`
    }
    const { db, by } = item
    return list([
      db !== undefined && t('titleVolume', { db: levelOf(db) }),
      by !== undefined && t(by < 0 ? 'titleLowered' : 'titleRaised', { db: Math.abs(by) }),
      this.#muteValue(item),
    ])
  }

  title = (fn: Fn): string => {
    switch (fn.type) {
      case 'set':
        if (fn.items.length === 0) return t('titleSet')
        return fn.items.length === 1 ? this.#itemTitle(fn.items[0]) : t('titleItems', { count: fn.items.length })
      case 'sequence':
        return t('use.sequence')
      case 'choose':
        return t('use.choose')
      case 'wait':
        return t('use.wait')
      case 'command': {
        const command = this.#from.data().commands[fn.command]
        return command ? this.#from.say(command.name) : t('target.missing')
      }
    }
  }

  /** 標題下方的補充。 */
  note = (fn: Fn): string => {
    switch (fn.type) {
      case 'set': {
        if (fn.items.length === 0) return t('function.empty')
        const until = t(`function.until.${fn.until}`)
        const name = fn.items.length === 1 ? this.itemName(fn.items[0]) : ''
        // 標題已經寫出選項或開關的名稱
        if (!name || this.title(fn).startsWith(name)) return until
        // 只有一項時，維持這樣是理所當然的
        return fn.until === 'stay' ? name : `${name}${mark('，', ', ')}${until}`
      }
      case 'sequence':
        return t('stepCount', { count: fn.steps.length })
      case 'choose':
        return list(fn.choices.map(({ name }) => this.choice(name)))
      case 'wait': {
        const [size, unit] = unitOf(fn.seconds)
        return `${fn.seconds / size} ${t(unit)}`
      }
      case 'command': {
        const { commands, plugins } = this.#from.data()
        const plugin = plugins[commands[fn.command]?.plugin]
        return plugin ? t('commandOf', { plugin: this.#from.say(plugin.name) }) : ''
      }
    }
  }

  choice = (name: string): string => name.trim() || t('name.untitled')
}

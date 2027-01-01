/** 自己畫的排法與小工具使用的核心接口：每一次放上畫面都建立一份，移除時清掉它用到的所有東西。 */
import { untrack } from 'svelte'
import { clampDb } from '../../layout/fader.ts'
import type { Direction, OptionValue } from '../../layout-plugins/api.ts'
import type { Host, HostState } from '../../layout-plugins/view.ts'
import type { Path } from '../../state/api.ts'
import type { Meter } from '../../style-plugins/api.ts'
import { canSetLevel } from '../fader/channel.ts'
import { createMeter } from '../fader/meter.ts'
import { reveal } from '../reveal.ts'
import { createParts, type PartsHost } from './parts.svelte.ts'
import { channelIn } from './state.ts'

export interface HostSetup extends Omit<PartsHost, 'lease' | 'isClosed'> {
  /** 哪一種排法或小工具；`save` 的內容記在它底下。 */
  id: string
  setOption: (key: string, value: OptionValue) => void
  /** 目前的資料；每次讀取都是最新的。 */
  state: () => HostState
}

const isPath = (at: unknown): at is Path => Array.isArray(at) && at.every((step) => Number.isInteger(step) && step >= 0)

/** 記住還在使用的東西，排法忘了移除時由這裡收尾。 */
class Leases {
  #open = new Set<() => void>()
  closed = false

  /** 回傳的函式只會執行一次。已經關閉時立刻收回。 */
  add = (stop: () => void): (() => void) => {
    const end = () => {
      if (this.#open.delete(end)) stop()
    }
    this.#open.add(end)
    if (this.closed) end()
    return end
  }

  close() {
    this.closed = true
    for (const end of [...this.#open]) end()
  }
}

export function createHost(setup: HostSetup): { host: Host; close: () => void } {
  const { panel, popups, board, id: own, state, setOption, onerror } = setup
  const leases = new Leases()
  /** 移除之後，還沒停下的計時器等不能再操作。 */
  const act =
    <A extends unknown[]>(run: (...args: A) => void) =>
    (...args: A) => {
      if (!leases.closed) untrack(() => run(...args))
    }

  /** 按住不放的推桿與按鈕；排法移除時要放開。 */
  const held = new Map<string, () => void>()
  const keep = (key: string, begin: () => void, end: () => void) => {
    if (held.has(key)) return
    held.set(key, leases.add(() => {
      held.delete(key)
      end()
    }))
    begin()
  }
  const hold = (id: string, isHeld: boolean) => {
    if (isHeld) keep(`fader ${id}`, () => panel.hold(id, true), () => panel.hold(id, false))
    else held.get(`fader ${id}`)?.()
  }

  const channelOf = (id: string) => channelIn(panel, id)
  const hasGroup = (id: string) => panel.groups.some((group) => group.id === id)
  const padOf = (id: string) => panel.pads.find((pad) => pad.id === id && pad.operable)

  /** 選單由排法自己畫，排法移除時沒有人能選，所以要關閉。 */
  const menus = new Map<string, () => void>()
  async function press(id: string, at: Path | undefined) {
    const status = await panel.pressPad(id, at)
    // 已經選好時只需要忘掉它
    if (status === 'done') menus.get(id)?.()
    if (status !== 'menu' || menus.has(id)) return
    menus.set(id, leases.add(() => {
      menus.delete(id)
      panel.closePad(id)
    }))
  }

  const meters = new Map<string, Meter>()
  function meter(id: string, direction: Direction = 'vertical'): Meter {
    const key = `${direction} ${id}`
    let made = meters.get(key)
    if (!made) {
      made = leased(createMeter({ board, id, isHorizontal: () => direction === 'horizontal', onerror }), leases.add)
      meters.set(key, made)
    }
    return made
  }

  /** 和內建畫面相同，只有編輯版面時可以換順序。 */
  function reorder(kind: 'group' | 'fader', id: string, before: string | null) {
    const { editor } = panel
    if (!editor.active || id === before) return
    const ids = panel.groups.map((group) => group.id)
    if (kind === 'group') {
      if (!ids.includes(id) || (before !== null && !ids.includes(before))) return
      editor.moveOutput(id, before, ids)
      void editor.commitOutputs()
      return
    }
    const peers = panel.groups.map(({ channels }) => channels.map((channel) => channel.id)).find((all) => all.includes(id))
    if (!peers || (before !== null && !peers.includes(before))) return
    editor.moveFader(id, before)
    void editor.commitOrder()
  }

  const host: Host = {
    get language() {
      return state().language
    },
    get groups() {
      return state().groups
    },
    get selected() {
      return state().selected
    },
    get main() {
      return state().main
    },
    get faders() {
      return state().faders
    },
    get pads() {
      return state().pads
    },
    get options() {
      return state().options
    },
    get switches() {
      return state().switches
    },
    get commands() {
      return state().commands
    },
    get editing() {
      return state().editing
    },
    get data() {
      return state().data
    },

    setLevel: act((id, db) => {
      const channel = channelOf(id)
      if (channel && canSetLevel(channel) && typeof db === 'number' && !Number.isNaN(db)) panel.setLevel(id, clampDb(db, channel.maxDb))
    }),
    hold: act((id, isHeld) => {
      const channel = channelOf(id)
      if (!isHeld || (channel && canSetLevel(channel))) hold(id, isHeld)
    }),
    setMute: act((id, mute) => {
      const channel = channelOf(id)
      if (channel?.operable && channel.muted !== null) panel.setMute(id, mute)
    }),
    setSolo: act((id, solo) => {
      const channel = channelOf(id)
      if (channel?.operable && !channel.isMaster && panel.settings.soloButton) panel.setSolo(id, solo)
    }),

    press: act((id, at) => {
      if (!padOf(id) || (at !== undefined && !isPath(at))) return
      // 忘了放開時，再按下前先放開
      held.get(`pad ${id}`)?.()
      keep(`pad ${id}`, () => void press(id, at && [...at]), () => panel.releasePad(id))
    }),
    release: act((id) => held.get(`pad ${id}`)?.()),

    run: act((fn) => {
      if (!panel.editor.active) void panel.runFunction(fn)
    }),

    select: act((id) => hasGroup(id) && panel.selectGroup(id)),
    fold: act((id, folded) => hasGroup(id) && panel.setFolded([id], folded)),
    reorder: act(reorder),

    setOption: act(setOption),
    save: act((data) => panel.saveShared(own, data ?? null)),

    openMenu: act((id, x, y) => (hasGroup(id) || channelOf(id)) && popups.openChannelMenu(id, x, y)),
    reveal: act((id) => {
      if (hasGroup(id)) reveal({ type: 'group', id }, 'nearest')
      else if (channelOf(id)) reveal({ type: 'fader', id }, 'nearest')
    }),
    edit: act((id) => {
      if (id === undefined) panel.editor.enter()
      else if (hasGroup(id) || channelOf(id)) panel.editor.openChannel(id)
    }),

    dbAt: (position) => panel.scale.dbAt(position),
    meter,
    parts: createParts({ ...setup, lease: leases.add, isClosed: () => leases.closed, hold }),
  }
  return { host, close: () => leases.close() }
}

/** 排法沒有自己移除的音量表，由 `lease` 收尾。 */
function leased(meter: Meter, lease: (stop: () => void) => () => void): Meter {
  const parts = new Map<Meter, Meter>()
  return {
    cover: (element) => lease(meter.cover(element) as () => void),
    peak: (element) => lease(meter.peak(element) as () => void),
    watch: (change) => (element) => lease(meter.watch(change)(element) as () => void),
    animate: (change) => (element) => lease(meter.animate(change)(element) as () => void),
    // 同一個部分每次都給相同的物件
    of(part) {
      const own = meter.of(part)
      let made = parts.get(own)
      if (!made) parts.set(own, (made = leased(own, lease)))
      return made
    },
  }
}

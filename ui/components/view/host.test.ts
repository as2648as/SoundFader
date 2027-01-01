/** 核心接口裡和畫面無關的部分；零件要在瀏覽器裡測，見 tests/e2e/view-plugins.spec.ts。 */
import { beforeEach, expect, test, vi } from 'vitest'
import type { Host, HostState } from '../../layout-plugins/view.ts'
import type { Fn, Method } from '../../state/api.ts'
import { FakeCore } from '../../state/fake/core.ts'
import { fakeModules } from '../../state/fake/modules.ts'
import { Panel } from '../../state/panel.svelte.ts'
import { FaderMove } from '../fader-move.svelte.ts'
import { ViewEvents, type Popups } from './events.svelte.ts'
import { createHost } from './host.svelte.ts'

class Recorder extends FakeCore {
  sent: [Method, unknown][] = []
  override request: FakeCore['request'] = (method, params) => {
    this.sent.push([method, params])
    return super.request(method, params)
  }
}

let core: Recorder
let panel: Panel
let host: Host
let close: () => void
const errors: unknown[] = []
const menus: unknown[] = []
const settle = () => vi.advanceTimersByTimeAsync(0)

beforeEach(async () => {
  vi.useFakeTimers()
  core = new Recorder(['zh-TW'])
  panel = new Panel({ connection: core, languages: ['zh-TW'], nextFrame: (run) => run(), now: () => 0, importModule: fakeModules() })
  const stop = panel.start()
  await settle()
  errors.length = 0
  menus.length = 0
  const popups: Popups = {
    menuPad: null,
    panelOwner: null,
    pressPad() {},
    openChannelMenu: (...args) => menus.push(args),
    togglePanel() {},
    closePanel() {},
    edit: (id) => (id === undefined ? panel.editor.enter() : panel.editor.openChannel(id)),
  }
  ;({ host, close } = createHost({
    panel,
    board: panel.meters,
    popups,
    events: new ViewEvents(panel, popups, new FaderMove(panel, () => {})),
    context: new Map(),
    placeInspector: () => () => {},
    id: 'studio/mine',
    setOption: panel.look.setLayoutOption,
    state: () => ({}) as HostState,
    onerror: (error) => errors.push(error),
  }))
  core.sent.length = 0
  return () => {
    close()
    stop()
    vi.useRealTimers()
  }
})

const sentTo = (prefix: string) => core.sent.filter(([method]) => method.startsWith(prefix))

test('音量超出範圍_停在推桿自己的上下限，再送到核心', () => {
  const { maxDb } = panel.groups[0].channels[0]
  for (const db of [99, -99, -3.26]) host.setLevel('f1', db)
  expect(sentTo('fader.set').map(([, params]) => params)).toEqual([
    { id: 'f1', db: maxDb },
    { id: 'f1', db: '-inf' },
    { id: 'f1', db: -3.3 },
  ])
})

test('軟體離線_音量、靜音、獨奏與按鈕都不送出', async () => {
  core.setOffline(true)
  await settle()
  core.sent.length = 0
  host.setLevel('f1', -3)
  host.hold('f1', true)
  host.setMute('f1', true)
  host.setSolo('f1', true)
  host.press('restart')
  expect(core.sent).toEqual([])
})

test('編輯版面時_音量、靜音、獨奏與按鈕都不送出，離開後恢復', () => {
  host.edit()
  core.sent.length = 0
  host.setLevel('f1', -3)
  host.hold('f1', true)
  host.setMute('f1', true)
  host.setSolo('f1', true)
  host.press('restart')
  expect(core.sent).toEqual([])
  panel.editor.leave()
  core.sent.length = 0
  host.setLevel('f1', -3)
  host.press('restart')
  expect(core.sent.map(([method]) => method)).toEqual(['fader.set', 'pad.press'])
})

test('從選單選的按鈕_按下後得到選單的位置，選了一項才執行', async () => {
  host.press('listen')
  host.release('listen')
  await settle()
  const [menu] = panel.pads.filter(({ id }) => id === 'listen').map((pad) => pad.menu)
  expect(menu).toEqual([])
  host.press('listen', [...menu!, 2])
  host.release('listen')
  await settle()
  expect(core.sent).toEqual([
    ['pad.press', { id: 'listen' }],
    ['pad.release', { id: 'listen' }],
    ['pad.press', { id: 'listen', at: [2] }],
    ['pad.release', { id: 'listen' }],
  ])
  expect(panel.pads.find(({ id }) => id === 'listen')).toMatchObject({ menu: null, current: 2 })
})

test('忘了放開就再按一次_先放開；選單位置不正確時不送出', () => {
  host.press('micall', ['1'] as never)
  expect(core.sent).toEqual([])
  host.press('micall')
  host.press('micall')
  expect(core.sent.map(([method]) => method)).toEqual(['pad.press', 'pad.release', 'pad.press'])
})

test('選單開著時排法移除_關閉選單，不留下沒有人選的', async () => {
  host.press('listen')
  await settle()
  core.sent.length = 0
  close()
  await settle()
  expect(core.sent.map(([method]) => method).toSorted()).toEqual(['pad.close', 'pad.release'])
  expect(panel.pads.find(({ id }) => id === 'listen')!.menu).toBeNull()
})

test('執行功能_格式和按鈕相同，內容相同時再執行一次就恢復；編輯版面時與格式不正確時不送出', async () => {
  const fn: Fn = { type: 'set', until: 'press', items: [{ faders: ['f1'], mute: true }] }
  host.run(fn)
  const circle: Record<string, unknown> = {}
  circle.self = circle
  host.run(circle as never)
  host.run(undefined as never)
  expect(core.sent).toEqual([['function.run', { function: fn }]])
  await settle()
  expect(panel.groups[0].channels[0].muted).toBe(true)
  host.run(fn)
  await settle()
  expect(panel.groups[0].channels[0].muted).toBe(false)
  host.edit()
  core.sent.length = 0
  host.run(fn)
  expect(core.sent).toEqual([])
})

test('有風險的指令_第一次只提示，再執行一次才會執行', async () => {
  const { id, name } = Object.values(panel.snapshot.commands).find(({ risky }) => risky)!
  const fn: Fn = { type: 'command', command: id }
  host.run(fn)
  await settle()
  expect([core.commands, panel.waitingAgain]).toEqual([[], panel.say(name)])
  host.run(fn)
  await settle()
  expect([core.commands, panel.waitingAgain]).toEqual([[id], null])
})

test('使用者關掉獨奏按鈕_不能獨奏', async () => {
  host.setSolo('f1', true)
  expect(sentTo('fader.solo')).toHaveLength(1)
  panel.updateSettings({ soloButton: false })
  core.sent.length = 0
  host.setSolo('f1', false)
  expect(core.sent).toEqual([])
})

test('沒有在編輯版面_不能換順序；編輯時不能移到別的輸出', async () => {
  host.reorder('fader', 'f3', 'f1')
  host.reorder('group', 'win', 'dac')
  expect(core.sent).toEqual([])
  host.edit()
  host.reorder('fader', 'f3', 'f5')
  host.reorder('fader', 'f3', 'f3')
  expect(sentTo('fader.order')).toEqual([])
  host.reorder('fader', 'f3', 'f1')
  await settle()
  expect(panel.groups[0].channels.map(({ id }) => id)).toEqual(['f3', 'f1', 'f2', 'f4', 'dac'])
})

test('選單_只開啟存在的推桿或輸出', () => {
  host.openMenu('nobody', 1, 2)
  host.openMenu('f1', 1, 2)
  host.openMenu('win', 3, 4)
  expect(menus).toEqual([['f1', 1, 2], ['win', 3, 4]])
})

test('存資料_記在自己的排法底下；不能存檔的內容不送出', async () => {
  const circle: unknown[] = []
  circle.push(circle)
  host.save(circle as never)
  host.save('x'.repeat(16_385))
  expect(core.sent).toEqual([])
  host.save({ a: 1, b: undefined } as never)
  await settle()
  expect(panel.snapshot.layoutShared).toEqual({ 'studio/mine': { a: 1 } })
  host.save(undefined as never)
  await settle()
  expect(panel.sharedOf('studio/mine')).toBeNull()
})

test('排法沒有移除的音量表_關閉後不再更新，也不能再放上', () => {
  const { watching } = panel.meters
  const levels: number[] = []
  const element = { style: {} } as HTMLElement
  const meter = host.meter('f1')
  meter.watch((level) => levels.push(level))(element)
  meter.of({ lane: 0 }).cover(element)
  const stop = meter.peak(element) as () => void
  expect(panel.meters.watching).toBe(watching + 3)
  stop()
  stop()
  expect(panel.meters.watching).toBe(watching + 2)
  close()
  expect(panel.meters.watching).toBe(watching)
  meter.watch((level) => levels.push(level))(element)
  expect(panel.meters.watching).toBe(watching)
})

test('同一支推桿的音量表_每次都是同一個物件，元件更新時才不會重新登記', () => {
  expect(host.meter('f1')).toBe(host.meter('f1'))
  expect(host.meter('f1').of({ lane: 0 })).toBe(host.meter('f1').of({ lane: 0 }))
  expect(host.meter('f1', 'horizontal')).not.toBe(host.meter('f1'))
})

test('更新音量的程式拋出錯誤_通知主程式，不影響其他推桿', () => {
  const levels: number[] = []
  const element = {} as HTMLElement
  host.meter('f1').watch(() => {
    throw new Error('壞掉')
  })(element)
  host.meter('f2').watch((level) => levels.push(level))(element)
  expect(errors.map(String)).toEqual(['Error: 壞掉'])
  expect(levels).toEqual([0])
})

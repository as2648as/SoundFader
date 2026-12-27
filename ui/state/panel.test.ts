import { beforeEach, expect, test, vi } from 'vitest'
import {
  type Changed,
  type Connection,
  type ConnectionHandlers,
  type Method,
  type Params,
  type Result,
} from './api.ts'
import { FakeCore } from './fake/core.ts'
import { Panel } from './panel.svelte.ts'

/** 介於面板與假核心之間：記下送出的操作，並可以延後回覆。 */
class Recorder implements Connection {
  core = new FakeCore(['zh-TW'])
  sent: [Method, unknown][] = []
  handlers!: ConnectionHandlers
  /** 設定後，每次 fader.set 都等測試依序放行才執行。 */
  waiting: (() => void)[] | null = null

  async request<M extends Method>(method: M, params: Params<M>): Promise<Result<M>> {
    this.sent.push([method, params])
    if (method === 'fader.set' && this.waiting) {
      const { waiting } = this
      await new Promise<void>((resolve) => waiting.push(resolve))
    }
    return this.core.request(method, params)
  }

  listen(handlers: ConnectionHandlers) {
    this.handlers = handlers
    return this.core.listen(handlers)
  }

  levels = () =>
    this.sent.filter(([method]) => method === 'fader.set').map(([, params]) => (params as { db: number }).db)
}

let connection: Recorder
let panel: Panel
let frames: (() => void)[]

const settle = () => vi.advanceTimersByTimeAsync(0)
const fader = (id: string) => panel.groups.flatMap((group) => group.channels).find((channel) => channel.id === id)!

function nextFrame() {
  const run = frames
  frames = []
  for (const callback of run) callback()
}

beforeEach(async () => {
  vi.useFakeTimers()
  connection = new Recorder()
  frames = []
  panel = new Panel({ connection, languages: ['zh-TW'], nextFrame: (run) => frames.push(run), now: () => 0 })
  const stop = panel.start()
  await settle()
  return () => {
    stop()
    vi.useRealTimers()
  }
})

test('同一個畫面內拖動多次_只送出最新的值', () => {
  panel.hold('f1', true)
  for (const db of [-11, -10, -9]) panel.setLevel('f1', db)
  expect(fader('f1').db).toBe(-9)
  nextFrame()
  expect(connection.levels()).toEqual([-9])
})

test('放開推桿_先送出最後的值再結束拖曳', () => {
  panel.hold('f1', true)
  panel.setLevel('f1', -9)
  panel.hold('f1', false)
  expect(connection.sent.slice(-2)).toEqual([
    ['fader.set', { id: 'f1', db: -9 }],
    ['fader.hold', { id: 'f1', held: false }],
  ])
})

test('推桿拉到最底_送出負無限大', () => {
  panel.setLevel('f1', -Infinity)
  nextFrame()
  expect(connection.levels()).toEqual(['-inf'])
})

test('較新的音量還沒確認_維持使用者的值，全部確認後改用核心的值', async () => {
  const waiting: (() => void)[] = []
  connection.waiting = waiting
  for (const db of [-9, -8]) {
    panel.setLevel('f1', db)
    nextFrame()
  }
  waiting[0]()
  await settle()
  expect(fader('f1').db).toBe(-8)
  waiting[1]()
  await settle()
  connection.core.changeElsewhere('f1', -20)
  expect(fader('f1').db).toBe(-20)
})

test('核心拒絕設定音量_回到核心的值', async () => {
  vi.spyOn(console, 'warn').mockImplementation(() => {})
  connection.core.setOffline(true)
  panel.setLevel('f1', -9)
  nextFrame()
  await settle()
  expect(fader('f1').db).toBe(-12)
})

test('變更通知跳號_重新取得完整狀態', async () => {
  connection.handlers.changed({ rev: 99, state: {} } satisfies Changed)
  await settle()
  expect(connection.sent.at(-1)![0]).toBe('state.get')
})

test('變更比快照先送達_重新取得完整狀態', async () => {
  const late = new Recorder()
  const next = new Panel({ connection: late, languages: ['zh-TW'], nextFrame: () => {}, now: () => 0 })
  const stop = next.start()
  // 核心送出快照後馬上又有變更；快照比較大，畫面可能先收到變更
  late.core.changeElsewhere('f1', -40)
  late.handlers.changed({ rev: 50, state: {} })
  await settle()
  expect(late.sent.map(([method]) => method)).toContain('state.get')
  stop()
})

test('視窗看不到時_停止更新音量表，看得到後再恢復', async () => {
  const meters = () => connection.sent.map(([method]) => method).filter((method) => method.startsWith('meters.'))
  expect(meters()).toEqual(['meters.subscribe'])
  panel.setVisible(false)
  // 看不到的期間推桿有增減，也不能恢復訂閱
  connection.core.setWindows(true)
  await settle()
  expect(meters()).toEqual(['meters.subscribe', 'meters.unsubscribe'])
  panel.setVisible(true)
  await settle()
  expect(meters().at(-1)).toBe('meters.subscribe')
})

test('插件還沒連線_連線後才取得圖示', async () => {
  const icons = () => connection.sent.filter(([method]) => method === 'plugin.icon').length
  const { rev } = await connection.core.request('state.get', {})
  const core = await connection.core.request('state.get', {})
  const plugin = { ...Object.values(core.plugins)[0], id: 'late', state: 'starting' as const }
  const icon = { plugin: 'late', id: 'app' }
  connection.handlers.changed({
    rev: rev + 1,
    state: { plugins: { late: plugin }, faders: { f1: { ...core.faders.f1, icon } } },
  })
  await settle()
  expect(icons()).toBe(0)
  vi.spyOn(console, 'warn').mockImplementation(() => {})
  connection.handlers.changed({ rev: rev + 2, state: { plugins: { late: { ...plugin, state: 'connected' } } } })
  await settle()
  expect(icons()).toBe(1)
})

test('重新顯示隱藏的項目_推桿與群組都回來', async () => {
  await panel.chooseMenuItem('f1', 'hide')
  await panel.chooseMenuItem('dac', 'hide')
  await settle()
  expect([panel.hasHidden, fader('f1')]).toEqual([true, undefined])
  panel.showHidden()
  await settle()
  expect([panel.hasHidden, fader('f1').id]).toEqual([false, 'f1'])
})

test('按鈕被移除_畫面不再顯示', async () => {
  const ids = () => panel.pads.map((pad) => pad.id)
  connection.core.propose()
  panel.pressMessageButton(panel.messages[0].id, 'accept')
  await settle()
  expect(ids()).toContain('meeting')
  panel.pressMessageButton(panel.messages[0].id, 'undo')
  await settle()
  expect(ids()).not.toContain('meeting')
})

test('隱藏同一個程式_所有群組都不顯示', async () => {
  connection.core.setWindows(true)
  await panel.chooseMenuItem('w3', 'hide')
  await settle()
  expect(['w3', 'w7', 'w8'].map(fader)).toEqual([undefined, undefined, undefined])
})

test('群組的裝置是目前預設_標題顯示標記，其他群組的選單可以設為預設', async () => {
  connection.core.setWindows(true)
  await settle()
  const badges = (id: string) => panel.groups.find((group) => group.id === id)!.badges.map((badge) => badge.label)
  expect([badges('ws'), badges('ws2')]).toEqual([['Windows 預設'], []])

  const items = panel.menuFor('ws2')!.sections.flatMap((section) => section.items)
  await panel.chooseMenuItem('ws2', items.find((item) => item.label === '設為Windows 預設')!.id)
  await settle()
  expect([badges('ws'), badges('ws2')]).toEqual([[], ['Windows 預設']])
})

test('跟著預設的選項_相同時標題只顯示預設，不同時用短名稱另外顯示', async () => {
  connection.core.setWindows(true)
  await settle()
  const badges = (id: string) => panel.groups.find((group) => group.id === id)!.badges.map((badge) => badge.label)
  connection.core.addFollower('windows/default', '另一個預設輸出', '另一個')
  await settle()
  expect([badges('ws'), badges('ws2')]).toEqual([['Windows 預設'], []])
  await connection.request('option.set', { id: 'windows/follower', item: 'ws2' })
  await settle()
  expect([badges('ws'), badges('ws2')]).toEqual([['Windows 預設'], ['另一個']])
  expect(panel.groups.find((group) => group.id === 'ws2')!.badges[0].note).toContain('另一個預設輸出')
})

test('設定為英文_共用文字與插件文字一起改變', async () => {
  connection.core.setWindows(true)
  panel.updateSettings({ language: 'en' })
  await settle()
  expect(fader('dac').title).toBe('Master')
  expect(panel.groups.find((group) => group.id === 'ws')!.name).toBe('Speakers')
})

test.each([
  ['需要處理時', 'needed', 'pad.failed', true],
  ['需要處理時', 'needed', 'plugin.offline', false],
  ['全部', 'all', 'plugin.offline', true],
  ['不跳出', 'none', 'pad.failed', false],
] as const)('訊息設為%s跳出 (%s)_收到 %s 是否跳出：%s', async (_label, popup, kind, shown) => {
  panel.updateSettings({ popup })
  await settle()
  if (kind === 'pad.failed') connection.core.fail(true)
  else connection.core.setOffline(true)
  expect(panel.toast !== null).toBe(shown)
  expect(panel.unread.count).toBe(1)
})

test('訊息視窗開著時收到訊息_不跳出也不算未讀', async () => {
  panel.openMessages()
  connection.core.fail(true)
  await settle()
  expect([panel.toast, panel.unread.count]).toEqual([null, 0])
})

test('關掉跳出的提案_留在訊息視窗等待決定', async () => {
  connection.core.propose()
  panel.dismissToast()
  await settle()
  expect([panel.toast, panel.messages.length]).toEqual([null, 1])
})

test('訊息項目的目標還不存在_沒有跳轉位置，套用後才有', async () => {
  connection.core.propose()
  expect(panel.messages[0].items.map((item) => item.target)).toEqual([null, null])
  panel.pressMessageButton(panel.messages[0].id, 'accept')
  await settle()
  expect(panel.messages[0].items.map((item) => item.target?.id)).toEqual(['meeting', 'ai'])
})

test('同意 AI 的改動_標示被改的項目，保留後取消標示並留下結果', async () => {
  connection.core.propose()
  await panel.pressMessageButton(panel.toast!.id, 'accept')
  const applied = panel.toast!
  const pad = () => panel.pads.find(({ id }) => id === 'meeting')!
  expect([fader('ai').aiMark?.flash, pad().aiMark?.flash, fader('f1').aiMark]).toEqual([true, true, null])
  expect(panel.groups.filter((group) => group.aiMark).map((group) => group.id)).toEqual(['vmic'])

  panel.updateSettings({ aiMark: 'tag' })
  expect(fader('ai').aiMark?.flash).toBe(false)
  panel.updateSettings({ aiMark: 'none' })
  expect(fader('ai').aiMark).toBeNull()
  panel.updateSettings({ aiMark: 'flash' })

  await panel.pressMessageButton(applied.id, 'keep')
  expect([fader('ai').aiMark, pad().aiMark, panel.toast]).toEqual([null, null, null])
  const kept = panel.messages.find(({ id }) => id === applied.id)!
  expect([kept.body, kept.items, kept.buttons]).toEqual(['已保留這些修改。', [], []])
})

test('等待同意的提案內容改變_再次跳出', async () => {
  connection.core.propose()
  const { id } = panel.toast!
  panel.hideToast()
  const { rev, messages } = await connection.core.request('state.get', {})
  const change = (body: string) => ({
    rev: rev + 1,
    state: { messages: { [id]: { ...messages[id], body, items: messages[id].items.slice(1) } } },
  })
  connection.handlers.changed(change('面板改變了'))
  expect(panel.toast).toMatchObject({ id, body: '面板改變了' })
})

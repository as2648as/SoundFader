import { beforeEach, expect, test, vi } from 'vitest'
import { createTestCells } from '../layout-plugins/test-cells.ts'
import {
  type Changed,
  type Connection,
  type ConnectionHandlers,
  type Method,
  type Params,
  type Result,
} from './api.ts'
import { FakeCore } from './fake/core.ts'
import { fakeModules } from './fake/modules.ts'
import { Panel } from './panel.svelte.ts'

/** 介於面板與假核心之間：記下送出的操作，並可以延後回覆。 */
class Recorder implements Connection {
  core = new FakeCore(['zh-TW'])
  sent: [Method, unknown][] = []
  handlers!: ConnectionHandlers
  /** 設定後，設定音量、調整排列與逐步復原都等測試依序放行才執行。 */
  waiting: (() => void)[] | null = null

  async request<M extends Method>(method: M, params: Params<M>): Promise<Result<M>> {
    this.sent.push([method, params])
    if (['fader.set', 'group.arrange', 'edit.step', 'edit.undo'].includes(method) && this.waiting) {
      const { waiting } = this
      await new Promise<void>((resolve) => waiting.push(resolve))
    }
    return this.core.request(method, params)
  }

  flush = vi.fn(async () => {})

  listen(handlers: ConnectionHandlers) {
    this.handlers = handlers
    return this.core.listen(handlers)
  }

  levels = () =>
    this.sent.filter(([method]) => method === 'fader.set').map(([, params]) => (params as { db: number }).db)
}

const fakeLayouts = (...ids: string[]) => ids.map((id) => ({ ...createTestCells(), id }))

let connection: Recorder
let panel: Panel
let frames: (() => void)[]

const settle = () => vi.advanceTimersByTimeAsync(0)
async function useFill() {
  panel.chooseLayout('soundfader.layouts/fill')
  await settle()
}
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
  panel = new Panel({ connection, languages: ['zh-TW'], nextFrame: (run) => frames.push(run), now: () => 0, importModule: fakeModules() })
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

test('調整後馬上結束_不等下一個畫面就送出，並等到送達', async () => {
  panel.setLevel('f1', -9)
  let sentBefore: unknown
  connection.flush.mockImplementation(async () => void (sentBefore = connection.levels()))
  await panel.flush()
  expect(sentBefore).toEqual([-9])
})

test('調整後馬上隱藏視窗_不等下一個畫面就送出', () => {
  panel.setLevel('f1', -9)
  panel.setVisible(false)
  expect(connection.levels()).toEqual([-9])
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
  connection.handlers.changed({ rev: 99, ticks: 0, state: {} } satisfies Changed)
  await settle()
  expect(connection.sent.at(-1)![0]).toBe('state.get')
})

test('變更比快照先送達_重新取得完整狀態', async () => {
  const late = new Recorder()
  const next = new Panel({ connection: late, languages: ['zh-TW'], nextFrame: () => {}, now: () => 0, importModule: fakeModules() })
  const stop = next.start()
  // 核心送出快照後馬上又有變更；快照比較大，畫面可能先收到變更
  late.core.changeElsewhere('f1', -40)
  late.handlers.changed({ rev: 50, ticks: 0, state: {} })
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
    rev: rev + 1, ticks: 0,
    state: { plugins: { late: plugin }, faders: { f1: { ...core.faders.f1, icon } } },
  })
  await settle()
  expect(icons()).toBe(0)
  vi.spyOn(console, 'warn').mockImplementation(() => {})
  connection.handlers.changed({ rev: rev + 2, ticks: 0, state: { plugins: { late: { ...plugin, state: 'connected' } } } })
  await settle()
  expect(icons()).toBe(1)
})

test('通用預設圖示_標示為回退圖示，明確自選的圖示則不是', async () => {
  connection.core.addManyOutputs()
  await settle()
  await connection.core.request('fader.update', { id: 'm2', icon: null })
  await settle()
  expect(fader('m2').icon).toEqual({ kind: 'builtin', name: 'volume-high' })
  expect(fader('m2').iconIsDefault).toBe(true)

  await connection.core.request('fader.update', { id: 'm2', icon: 'headphones' })
  await settle()
  expect(fader('m2').iconIsDefault).toBe(false)
})

test('總推桿和群組的識別碼不同_選單與側欄仍是群組的', async () => {
  const { rev, faders, groups, options } = await connection.core.request('state.get', {})
  const { dac, ...others } = faders
  const swap = (ids: readonly string[]) => ids.map((id) => (id === 'dac' ? 'f99' : id))
  const own = Object.values(options).map((option) => [option.id, { ...option, targets: swap(option.targets) }])
  connection.handlers.changed({
    rev: rev + 1, ticks: 0,
    state: {
      faders: { ...others, dac: null, f99: { ...dac, id: 'f99', title: 'icon' } },
      groups: { dac: { ...groups.dac, faders: swap(groups.dac.faders) } },
      options: Object.fromEntries(own),
    },
  })
  const menu = panel.menuFor('dac')!
  expect(menu.title).toBe(panel.groups.find(({ id }) => id === 'dac')!.name)
  expect(panel.menuFor('f99')).toEqual(menu)
  expect(panel.groups.find(({ id }) => id === 'dac')!.titleStyle).toBe('icon')

  panel.editor.toggleChannel('dac')
  expect(panel.editor.selection).toEqual({ kind: 'channel', id: 'f99' })
  panel.editor.toggleChannel('dac')
  expect(panel.editor.selection).toBeNull()

  connection.sent = []
  await panel.chooseMenuItem('f99', 'hide')
  expect(connection.sent[0]).toEqual(['group.update', { id: 'dac', hidden: true }])
})

test('整體標題設定與總推桿自己的設定不同_群組以總推桿自己的為準', async () => {
  const styles = () => panel.groups.slice(0, 2).map((group) => group.titleStyle)
  expect(styles()).toEqual(['text', 'text'])
  panel.updateSettings({ title: 'both' })
  await settle()
  const { rev, faders, groupOrder } = await connection.core.request('state.get', {})
  const master = { ...faders[groupOrder[0]], title: 'icon' as const }
  connection.handlers.changed({ rev: rev + 1, ticks: 0, state: { faders: { [master.id]: master } } })
  expect(styles()).toEqual(['icon', 'both'])
})

test('編輯版面時_隱藏的項目排在最後並可重新顯示，離開後不列出', async () => {
  const shown = () => panel.groups.map(({ id, hidden, channels }) => [id, hidden, channels[0].id])
  await panel.chooseMenuItem('f1', 'hide')
  await panel.chooseMenuItem('dac', 'hide')
  await settle()
  expect(shown().map(([id]) => id)).toEqual(['win', 'vmic', 'phone'])

  panel.editor.enter()
  expect(shown().at(-1)).toEqual(['dac', true, 'f2'])
  expect(panel.groups.at(-1)!.channels.at(-1)).toMatchObject({ id: 'f1', hidden: true })

  await panel.chooseMenuItem('dac', 'hide')
  await settle()
  panel.editor.leave()
  expect(shown()[0]).toEqual(['dac', false, 'f2'])
  expect(fader('f1')).toBeUndefined()
})

test('編輯時顯示來源的電平_關閉後不再訂閱', async () => {
  const subscribed = () =>
    connection.sent
      .filter(([method]) => method === 'meters.subscribe')
      .map(([, params]) => (params as Params<'meters.subscribe'>).sources)
      .at(-1)
  panel.editor.watchSources(['mic'])
  await settle()
  expect(subscribed()).toEqual(['mic'])
  panel.editor.watchSources([])
  await settle()
  expect(subscribed()).toEqual([])
})

test('切換到別的群組_不再選取原本的推桿', () => {
  panel.editor.openChannel('f5')
  expect([panel.selectedGroup!.id, panel.editor.selection]).toEqual(['win', { kind: 'channel', id: 'f5' }])
  panel.selectGroup('win')
  expect(panel.editor.selection).not.toBeNull()
  panel.selectGroup('dac')
  expect(panel.editor.selection).toBeNull()
})

test('刪除推桿後復原_回到原位並重新選取', async () => {
  const ids = () => panel.groups[0].channels.map(({ id }) => id)
  panel.editor.openChannel('f2')
  connection.core.unlink('f2')
  await panel.editor.removeFader('f2')
  expect(ids()).toEqual(['f1', 'f3', 'f4', 'dac'])
  const deleted = panel.editor.selection!
  if (deleted.kind !== 'deleted') throw new Error('沒有顯示已刪除')
  await panel.editor.undo(deleted)
  expect(ids()).toEqual(['f1', 'f2', 'f3', 'f4', 'dac'])
  expect(panel.editor.selection).toEqual({ kind: 'channel', id: 'f2' })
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

test('隱藏一支推桿_同一個程式在其他輸出的仍顯示', async () => {
  connection.core.setWindows(true)
  await panel.chooseMenuItem('w3', 'hide')
  await settle()
  expect(['w3', 'w7', 'w8'].map((id) => fader(id) !== undefined)).toEqual([false, true, true])
})

test('預設輸出與通訊裝置_標題分別標示，同一個裝置時都顯示，選單可以改選', async () => {
  connection.core.setWindows(true)
  await settle()
  const badges = () =>
    ['ws', 'ws2'].map((id) => panel.groups.find((group) => group.id === id)!.badges.map(({ label }) => label))
  expect(badges()).toEqual([['預設'], ['通訊']])

  const items = panel.menuFor('ws2')!.sections.flatMap((section) => section.items)
  const choice = items.find((item) => item.label === '設為Windows 預設輸出')!
  expect(choice.symbol).toMatch(/^data:image\/svg\+xml;base64,/)
  await panel.chooseMenuItem('ws2', choice.id)
  await settle()
  expect(badges()).toEqual([[], ['預設', '通訊']])
})

test('編輯版面時_選單裡會改變聲音的項目不能選，離開後恢復', async () => {
  connection.core.setWindows(true)
  await settle()
  const disabled = (id: string) =>
    panel.menuFor(id)!.sections.flatMap(({ items }) => items).filter(({ enabled }) => !enabled).map(({ label }) => label)
  expect([...disabled('f1'), ...disabled('ws2')]).toEqual([])
  panel.editor.enter()
  expect(disabled('f1')).toEqual(['靜音', '獨奏'])
  expect(disabled('ws2')).toContain('設為Windows 預設輸出')
  expect(disabled('ws2')).not.toContain('隱藏輸出')
  panel.editor.leave()
  expect([...disabled('f1'), ...disabled('ws2')]).toEqual([])
})

test('等待中的按鈕_結束時間換成畫面的時鐘，每次收到狀態都重新換算', async () => {
  const { pads, rev } = panel.snapshot
  const micall = { ...pads.micall, wait: { ends: 9_000, seconds: 5 } }
  connection.handlers.changed({ rev: rev + 1, ticks: 4_000, state: { pads: { micall } } })
  const wait = () => panel.pads.find(({ id }) => id === 'micall')!.wait
  expect(wait()).toEqual({ seconds: 5, ends: 5_000 })
  connection.handlers.changed({ rev: rev + 2, ticks: 6_000, state: {} })
  expect(wait()).toEqual({ seconds: 5, ends: 3_000 })
})

test('標題的選項顯示短名稱，關閉時顯示選項名稱，提示一律用完整名稱', async () => {
  connection.core.setWindows(true)
  await settle()
  const title = () => panel.groups.find((group) => group.id === 'ws')!.titleOptions[0]
  expect(title()).toMatchObject({ label: '虛擬音效', note: '虛擬音效：關閉', off: true })
  await connection.request('function.run', { function: { type: 'set', until: 'stay', items: [{ option: title().id, item: 'dolby' }] } })
  await settle()
  expect(title()).toMatchObject({ label: 'Dolby Atmos', note: '虛擬音效：Dolby Atmos for Headphones', off: false })
})

test('輸出有八個聲道_分開時只畫推桿用到的', async () => {
  connection.core.addSurround()
  await settle()
  expect(fader('theater').lanes).toEqual([0, 1, 2, 3, 4, 5, 6, 7])
  expect(fader('recorder').lanes).toEqual([0, 1, 2, 3])
})

test('選單的隱藏_推桿、輸出與會同時出現在各裝置的程式，都說明去哪裡找回', async () => {
  connection.core.setWindows(true)
  await settle()
  const notes = ['f1', 'dac', 'w1', 'ws'].map((id) => panel.menuFor(id)!.sections.at(-1)!.items[0].detail)
  expect(notes).toEqual(Array(4).fill('可到「設定」的插件頁重新顯示'))
})

test('隱藏的項目不列在選單，重新顯示後回到原位', async () => {
  connection.core.setWindows(true)
  await settle()
  const choices = () => panel.menuFor('ws')!.sections.flatMap(({ items }) => items.flatMap(({ page }) => page?.items ?? []).filter(({ kind }) => kind === 'radio'))
  const before = choices().map(({ id }) => id)
  const hidden = choices().find(({ checked }) => !checked)!.id
  const [, id, item] = hidden.split('\n')
  const update = async (hide: boolean) => {
    await connection.request('option.item.update', { id, item, hidden: hide })
    await settle()
    return choices().map((choice) => choice.id)
  }
  expect(await update(true)).toEqual(before.filter((choice) => choice !== hidden))
  expect(await update(false)).toEqual(before)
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

/** 用同一個核心重新開啟面板。 */
async function reopen() {
  const opened = new Panel({ connection, languages: ['zh-TW'], nextFrame: (run) => frames.push(run), now: () => 0, importModule: fakeModules() })
  opened.start()
  await settle()
  return opened
}

/** 執行時面板收不到變更，下一個變更跳號而重新取得快照。 */
async function miss(run: () => void) {
  const stop = connection.core.listen({ ...connection.handlers, changed: () => {} })
  run()
  stop()
  connection.core.listen(connection.handlers)
  const { rev } = await connection.core.request('state.get', {})
  connection.handlers.changed({ rev: rev + 1, ticks: 0, state: {} })
  await settle()
}

test('開啟時就有需要處理的訊息_跳出，按鈕不閃爍', async () => {
  connection.core.fail(true)
  const opened = await reopen()
  expect(opened.toast).not.toBeNull()
  expect(opened.pads.find(({ id }) => id === 'micall')!.failures).toBe(0)
})

test('開啟時有好幾則需要處理的訊息_跳出最新的一則', async () => {
  connection.core.offerUpdate('9.9.9', '')
  vi.advanceTimersByTime(1000)
  connection.core.propose()
  const { messages, toast } = await reopen()
  expect(messages).toHaveLength(2)
  expect(toast?.id).toBe(messages[0].id)
})

test.each([
  ['已經看過', () => connection.core.propose(), () => connection.core.request('message.read', {})],
  ['，但設定不跳出', () => connection.core.propose(), () => connection.core.request('settings.update', { popup: 'none' })],
  ['，但不需要處理', () => connection.core.setOffline(true), () => connection.core.request('settings.update', { popup: 'all' })],
  ['，但還沒完成第一次開啟', () => connection.core.propose(), () => connection.core.startSetup()],
])('開啟時就有訊息%s_不跳出', async (_name, post, arrange) => {
  post()
  arrange()
  const opened = await reopen()
  expect([opened.toast, opened.messages.length]).toEqual([null, 1])
})

test.each([
  ['需要處理', 'needed', () => connection.core.fail(true)],
  ['全部跳出', 'all', () => connection.core.setOffline(true)],
] as const)('漏接的訊息 (%s)_重新取得快照後跳出，收起後不再跳出', async (_name, popup, post) => {
  panel.updateSettings({ popup })
  await settle()
  await miss(post)
  expect(panel.toast).not.toBeNull()
  panel.hideToast()
  await miss(() => connection.core.setPadText('restart', '重新啟動'))
  expect(panel.pads.find(({ id }) => id === 'restart')!.text).toBe('重新啟動')
  expect([panel.toast, panel.messages.length]).toEqual([null, 1])
})

test('漏接訊息時訊息視窗開著_不跳出也不算未讀', async () => {
  panel.openMessages()
  await miss(() => connection.core.fail(true))
  await settle()
  expect([panel.toast, panel.messages.length, panel.unread.count]).toEqual([null, 1, 0])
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
    rev: rev + 1, ticks: 0,
    state: { messages: { [id]: { ...messages[id], body, items: messages[id].items.slice(1) } } },
  })
  connection.handlers.changed(change('面板改變了'))
  expect(panel.toast).toMatchObject({ id, body: '面板改變了' })
})

test('同一支推桿又無法調整_訊息沿用原本的編號，收起後再次跳出', async () => {
  const fail = async (time: number) => {
    const message = {
      id: 'm9', time, kind: 'fader.failed', level: 'warning', title: '無法調整', body: null, items: [], buttons: [],
      target: { type: 'fader', id: 'f1' }, read: false, attention: true, outcome: null,
    } as const
    connection.handlers.changed({ rev: panel.snapshot.rev + 1, ticks: 0, state: { messages: { m9: { ...message, items: [], buttons: [] } } } })
    await settle()
  }
  await fail(1)
  expect(panel.toast?.id).toBe('m9')
  panel.hideToast()
  await fail(1)
  expect(panel.toast).toBeNull()
  await fail(2)
  expect(panel.toast?.id).toBe('m9')
})

test('總覽連續調整不同的群組_核心確認前後都看得到兩次的結果', async () => {
  await useFill()
  const { editor } = panel
  const saved = () => ['dac', 'win'].map((id) => panel.groups.find((group) => group.id === id)!.layoutData)
  const shown = () => [...saved(), panel.layoutShared]
  const waiting: (() => void)[] = (connection.waiting = [])
  editor.arrange('soundfader.layouts/fill', { data: { dac: 1 }, shared: ['a'] }, null)
  void editor.commitArrangement()
  editor.arrange('soundfader.layouts/fill', { data: { win: 2 } }, editor.arrangement)
  void editor.commitArrangement()
  expect(shown()).toEqual([1, 2, ['a']])
  for (const confirm of waiting) {
    confirm()
    await settle()
    expect(shown()).toEqual([1, 2, ['a']])
  }
  expect(editor.arrangement).toBeNull()
  expect(shown()).toEqual([1, 2, ['a']])
})

test('排法決定折疊哪些群組_確認前就看得到，之後改用核心的狀態', async () => {
  await useFill()
  const { editor } = panel
  const folded = () => panel.groups.filter((group) => group.folded).map(({ id }) => id)
  const waiting: (() => void)[] = (connection.waiting = [])
  editor.arrange('soundfader.layouts/fill', { folded: { dac: true, win: true } }, null)
  void editor.commitArrangement()
  editor.arrange('soundfader.layouts/fill', { folded: { win: false } }, editor.arrangement)
  void editor.commitArrangement()
  expect(folded()).toEqual(['dac'])
  for (const confirm of waiting) {
    confirm()
    await settle()
    expect(folded()).toEqual(['dac'])
  }
  connection.waiting = null
  panel.setFolded(['dac'], false)
  await settle()
  expect(folded()).toEqual([])
})

test('總覽拖曳後回到原位_不送出，上一次的也不重送', async () => {
  await useFill()
  const { editor } = panel
  connection.waiting = []
  const sent = () => connection.sent.filter(([method]) => method === 'group.arrange')
  editor.arrange('soundfader.layouts/fill', { shared: 1 }, null)
  editor.arrange('soundfader.layouts/fill', {}, null)
  await editor.commitArrangement()
  expect(sent()).toEqual([])
  editor.arrange('soundfader.layouts/fill', { shared: 2 }, null)
  void editor.commitArrangement()
  const base = editor.arrangement
  editor.arrange('soundfader.layouts/fill', { shared: 3 }, base)
  editor.arrange('soundfader.layouts/fill', {}, base)
  void editor.commitArrangement()
  expect(sent()).toHaveLength(1)
  expect(panel.layoutShared).toBe(2)
})

test('總覽拖曳到一半取消_留下上一次還沒確認的調整', async () => {
  await useFill()
  const { editor } = panel
  const waiting: (() => void)[] = (connection.waiting = [])
  editor.arrange('soundfader.layouts/fill', { shared: 1 }, null)
  void editor.commitArrangement()
  editor.arrange('soundfader.layouts/fill', { shared: 2 }, editor.arrangement)
  editor.cancelArrangement()
  expect(panel.layoutShared).toBe(1)
  waiting[0]()
  await settle()
  editor.arrange('soundfader.layouts/fill', { shared: null }, null)
  expect(panel.layoutShared).toBeNull()
  editor.cancelArrangement()
  expect(panel.layoutShared).toBe(1)
})

test('調整後核心還沒確認就復原_退回剛才的調整', async () => {
  await useFill()
  const { editor } = panel
  const adjust = (shared: number) => {
    editor.arrange('soundfader.layouts/fill', { shared }, editor.arrangement)
    void editor.commitArrangement()
    editor.startStep()
  }
  editor.enter()
  await settle()
  expect(editor.canUndo).toBe(false)
  const waiting: (() => void)[] = (connection.waiting = [])
  const confirmAll = async () => {
    for (const confirm of waiting.splice(0)) {
      confirm()
      await settle()
    }
  }
  adjust(1)
  expect(editor.canUndo).toBe(true)
  void editor.undoStep()
  await confirmAll()
  expect(panel.layoutShared).toBeNull()
  expect(editor.canUndo).toBe(false)

  // 連續調整兩次只退回最後一次；多按的一次沒有東西可以退回，不必說明
  adjust(1)
  adjust(2)
  void editor.undoStep()
  await confirmAll()
  expect(panel.layoutShared).toBe(1)
  for (let times = 0; times < 2; times++) void editor.undoStep()
  await confirmAll()
  expect(panel.layoutShared).toBeNull()
  expect(editor.canUndo).toBe(false)
})

test('修改沒有實際改變_還沒確認就復原時不說明沒有內容可以復原', async () => {
  await useFill()
  const { editor } = panel
  editor.enter()
  await settle()
  const waiting: (() => void)[] = (connection.waiting = [])
  editor.arrange('soundfader.layouts/fill', { shared: null }, null)
  void editor.commitArrangement()
  void editor.undoStep()
  for (const confirm of waiting) {
    confirm()
    await settle()
  }
  expect(connection.sent.filter(([method]) => method === 'edit.undo')).toHaveLength(1)
  expect(editor.undoProblem).toBeNull()
  expect(editor.canUndo).toBe(false)
})

test('排法還沒載入_先標示等待，太久改用備用的，載入後換上', async () => {
  let loaded = (_: unknown) => {}
  const slow = new Recorder()
  const next = new Panel({
    connection: slow,
    languages: ['zh-TW'],
    nextFrame: () => {},
    now: () => 0,
    importModule: (...file) =>
      file[1] === 'layouts' ? new Promise((resolve) => (loaded = resolve)) : fakeModules()(...file),
  })
  const stop = next.start()
  await settle()
  expect(next.layoutPending).toBe(true)
  await vi.advanceTimersByTimeAsync(3000)
  expect(next.layoutPending).toBe(false)
  expect(next.layout.id).toBe('soundfader.app/fallback')
  loaded(await fakeModules()('soundfader.layouts', 'layouts', 1))
  await settle()
  expect(next.layout.id).toBe('soundfader.layouts/single')
  expect(next.snapshot.plugins['soundfader.layouts'].layouts?.items.map(({ id }) => id)).toContain('soundfader.layouts/pack')
  stop()
})

test('核心正在忙、還沒回覆載入的結果_其他插件照樣載入', async () => {
  const busy = new Recorder()
  const next = new Panel({
    connection: busy,
    languages: ['zh-TW'],
    nextFrame: () => {},
    now: () => 0,
    importModule: fakeModules(),
  })
  const request = busy.request.bind(busy)
  busy.request = (method, params) => (method === 'page.module' ? new Promise(() => {}) : request(method, params))
  const stop = next.start()
  await settle()
  expect(next.layout.id).toBe('soundfader.layouts/single')
  expect(next.stylePending).toBe(false)
  expect(next.stylesOf('soundfader.styles')).not.toEqual([])
  stop()
})

test('排法的檔案不能用_回報失敗，重新啟動後再載入一次', async () => {
  let attempts = 0
  const broken = new Recorder()
  const next = new Panel({
    connection: broken,
    languages: ['zh-TW'],
    nextFrame: () => {},
    now: () => 0,
    importModule: async (...file) => (++attempts === 1 ? { default: 'x' } : fakeModules()(...file)),
  })
  const stop = next.start()
  await settle()
  const layouts = () => next.snapshot.plugins['soundfader.layouts'].layouts
  expect(layouts()?.state).toBe('failed')
  expect(next.layout.id).toBe('soundfader.app/fallback')
  await next.request('plugin.restart', { id: 'soundfader.layouts' })
  await settle()
  expect(layouts()?.state).toBe('ready')
  expect(next.layout.id).toBe('soundfader.layouts/single')
  stop()
})

test('插件的順序_內建照核心給的，自行加入的依名稱，總覽的排法也相同', async () => {
  const added = new Recorder()
  const next = new Panel({
    connection: added,
    languages: ['zh-TW'],
    nextFrame: () => {},
    now: () => 0,
    importModule: fakeModules({ external: { layouts: fakeLayouts('stack') } }),
  })
  const stop = next.start()
  await settle()
  const base = next.snapshot.plugins['soundfader.layouts']
  const plugin = (id: string, name: string) => ({ ...base, id, name, builtin: false, order: 0 })
  added.handlers.changed({
    rev: next.snapshot.rev + 1, ticks: 0,
    state: { plugins: { a: plugin('a', '混音 10'), b: plugin('b', '混音 9') } },
  })
  await settle()
  expect(next.plugins.slice(1).map(({ id }) => id)).toEqual(['soundfader.layouts', 'soundfader.styles', 'b', 'a'])
  expect([...new Set(next.layouts.map(({ id }) => id.split('/')[0]))]).toEqual(['soundfader.layouts', 'b', 'a'])
  stop()
})

test('釘選的排法_依排法的順序列出，找不到的先不顯示也不刪掉，目前的一定在裡面', async () => {
  const shown = () => panel.pinnedLayouts.map(({ id }) => id.split('/')[1])
  expect(shown()).toEqual(['single', 'fill'])
  panel.updateSettings({ pinnedLayouts: ['external/removed', 'soundfader.layouts/grid', 'soundfader.layouts/pack'] })
  expect(shown()).toEqual(['single', 'pack', 'grid'])
  panel.togglePinned('soundfader.layouts/pack')
  await settle()
  expect(panel.settings.pinnedLayouts).toEqual(['external/removed', 'soundfader.layouts/grid'])
  panel.togglePinned('soundfader.layouts/pack')
  await settle()
  expect(panel.settings.pinnedLayouts).toEqual(['external/removed', 'soundfader.layouts/grid', 'soundfader.layouts/pack'])
  panel.chooseLayout('soundfader.layouts/grid')
  expect(shown()).toEqual(['pack', 'grid'])
})

test('暫時改用備用的排法_不存檔，方向與高度照原本的排法；使用者自己選排法後以選的為準', async () => {
  await useFill()
  panel.updateSettings({ layoutOptions: { 'soundfader.layouts/fill': { direction: 'vertical', verticalHeight: 200 } } })
  expect(panel.showFallback()).toBe(true)
  expect(panel.showFallback()).toBe(false)
  expect([panel.layout.id, panel.settings.layout]).toEqual(['soundfader.app/fallback', 'soundfader.layouts/fill'])
  expect(panel.layoutOptions).toMatchObject({ direction: 'vertical', verticalHeight: 200 })
  await settle()
  expect((await connection.core.request('state.get', {})).settings.layout).toBe('soundfader.layouts/fill')
  panel.chooseLayout('soundfader.layouts/fill')
  expect(panel.layout.id).toBe('soundfader.layouts/fill')
})

test('暫時改用備用的排法時由AI換排法_馬上換成新的，再換回原本的也能用', async () => {
  await useFill()
  panel.showFallback()
  for (const id of ['soundfader.layouts/pack', 'soundfader.layouts/fill']) {
    await connection.core.request('settings.update', { layout: id })
    await settle()
    expect(panel.layout.id).toBe(id)
  }
})

test('選的排法找不到_用備用的排法，不改用其他排法，也不看名稱相同的選項', async () => {
  const outside = { 'external/gone': { direction: 'vertical', verticalHeight: 200 } }
  panel.updateSettings({ layout: 'external/gone', layoutOptions: outside })
  expect(panel.layout.id).toBe('soundfader.app/fallback')
  expect(panel.layoutOptions).toMatchObject({ direction: 'horizontal', verticalHeight: 'auto' })
  panel.updateSettings({ layout: 'soundfader.layouts/single' })
  expect(panel.layout.id).toBe('soundfader.layouts/single')
})

test('改選項_各種排法分開記住，沒有宣告或值不對的不送出', async () => {
  const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
  panel.setLayoutOption('direction', 'horizontal')
  panel.setLayoutOption('direction', 'diagonal')
  panel.setLayoutOption('columns', '2')
  await useFill()
  panel.setLayoutOption('verticalHeight', 'auto')
  panel.setLayoutOption('verticalHeight', 9999)
  await settle()
  expect(panel.settings.layoutOptions).toEqual({
    'soundfader.layouts/single': { direction: 'horizontal' },
    'soundfader.layouts/fill': { verticalHeight: 'auto' },
  })
  expect(warn).toHaveBeenCalledTimes(3)
  warn.mockRestore()
})

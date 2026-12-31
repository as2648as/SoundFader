import type { Page } from '@playwright/test'
import { expect, openLayouts, recordRequests, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const assign = (page: Page, id: string, keys: string | null, replace = false) =>
  page.evaluate((params) => window.fakeCore.request('shortcut.set', params), { id, keys, replace })
/** 加上「按住說話」的按鈕並指定快捷鍵；按住時 f9 取消靜音。 */
async function addTalk(page: Page, keys: string) {
  await page.evaluate(() => {
    window.fakeCore.addTalkPad()
    return window.fakeCore.request('fader.mute', { id: 'f9', mute: true })
  })
  await assign(page, 'talk', keys)
}
const isMuted = (page: Page, id: string) =>
  page.evaluate(async (fader) => (await window.fakeCore.request('state.get', {})).faders[fader].mute, id)
const settings = (page: Page) => page.evaluate(async () => (await window.fakeCore.request('state.get', {})).settings)
const settingsPage = (page: Page) => page.getByRole('tabpanel')
const isEditing = (page: Page) => page.evaluate(() => window.panel.editor.active)
const layouts = (page: Page) => page.evaluate(() => window.panel.layouts.map(({ id }) => id))
/** 會改變音量、版面或設定的操作。 */
const changesOf = async (sent: Awaited<ReturnType<typeof recordRequests>>) =>
  (await sent.jsonValue()).map(({ method }) => method).filter((method) => !/^(state|core|window|client)\.|^edit\.step$|\.texts$/.test(method))

test('一開始_只有復原與重新載入有快捷鍵', async ({ panel }) => {
  const { features, pads } = await panel.core()
  expect(features.filter(({ keys }) => keys !== null).map(({ id, keys }) => [id, keys])).toEqual([
    ['undo', 'Ctrl+KeyZ'],
    ['reload', 'Ctrl+KeyR'],
  ])
  expect(Object.values(pads).every(({ shortcut }) => shortcut === null)).toBe(true)
})

test.describe('本身的功能', () => {
  test('進入與離開編輯、開啟與關閉設定_按一次換一次', async ({ page }) => {
    await assign(page, 'edit', 'KeyE')
    await assign(page, 'settings', 'Ctrl+Comma')
    await page.keyboard.press('e')
    expect(await isEditing(page)).toBe(true)
    await page.keyboard.press('e')
    expect(await isEditing(page)).toBe(false)
    await page.keyboard.press('Control+,')
    await expect(settingsPage(page)).toBeVisible()
    await page.keyboard.press('Control+,')
    await expect(settingsPage(page)).toHaveCount(0)
  })

  test('顯示或隱藏 SoundFader_主畫面與設定頁都有作用，輸入文字時沒有', async ({ panel, page }) => {
    await assign(page, 'window', 'KeyH')
    const count = () => page.evaluate(() => window.fakeCore.windowToggles)
    await page.keyboard.press('h')
    await expect.poll(count).toBe(1)
    await panel.level('f1').click()
    await page.keyboard.press('h')
    await page.keyboard.press('Escape')
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await page.keyboard.press('h')
    await expect.poll(count).toBe(2)
  })

  test('設定頁開著時按編輯的快捷鍵_回到主畫面開始編輯', async ({ page }) => {
    await assign(page, 'edit', 'KeyE')
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await page.keyboard.press('e')
    await expect(page.getByRole('button', { name: '完成', exact: true })).toBeVisible()
  })

  test('靜音與獨奏_作用在滑鼠指著的推桿，沒有指著時是焦點所在的，都沒有就不作用', async ({ panel, page }) => {
    await page.evaluate(() => window.panel.updateSettings({ soloButton: true }))
    await assign(page, 'mute', 'KeyM')
    await assign(page, 'solo', 'KeyS')
    await panel.slider('f1').focus()
    await panel.slider('f2').hover()
    await page.keyboard.press('m')
    expect([await isMuted(page, 'f1'), await isMuted(page, 'f2')]).toEqual([false, true])
    await page.keyboard.press('s')
    expect((await panel.core()).faders.f2.solo).toBe(true)
    await page.keyboard.press('s')
    await page.mouse.move(5, 5)
    await page.keyboard.press('m')
    expect([await isMuted(page, 'f1'), await isMuted(page, 'f2')]).toEqual([true, true])
    await page.evaluate(() => (document.activeElement as HTMLElement).blur())
    const sent = await recordRequests(page)
    await page.keyboard.press('m')
    expect(await changesOf(sent)).toEqual([])
  })

  test('切換到第幾個排法_沒有那麼多時不作用', async ({ page }) => {
    const [first, second] = await layouts(page)
    await assign(page, 'layout1', 'Alt+Digit1')
    await assign(page, 'layout2', 'Alt+Digit2')
    await assign(page, 'layout9', 'Alt+Digit9')
    await page.keyboard.press('Alt+2')
    await expect.poll(async () => (await settings(page)).layout).toBe(second)
    await page.keyboard.press('Alt+1')
    await expect.poll(async () => (await settings(page)).layout).toBe(first)
    await page.keyboard.press('Alt+9')
    expect((await settings(page)).layout).toBe(first)
  })

  test('復原改成別的按鍵_原本的 Ctrl+Z 不再作用，按鈕說明跟著改', async ({ panel, page }) => {
    await assign(page, 'undo', 'Alt+KeyU')
    await panel.startEditing()
    await panel.pad('micall').press('ArrowDown')
    const undo = page.getByRole('button', { name: '復原上一步 (Alt+U)' })
    await expect(undo).toBeEnabled()
    await page.keyboard.press('Control+z')
    await expect(undo).toBeEnabled()
    await page.keyboard.press('Alt+u')
    await expect(undo).toBeDisabled()
  })

  test('按 Ctrl+R_重新載入，正在輸入文字與開著設定頁時也一樣', async ({ page }) => {
    for (const prepare of [
      async () => {},
      () => page.getByRole('button', { name: '設定', exact: true }).click(),
    ]) {
      await prepare()
      await page.evaluate(() => Object.assign(window, { isOld: true }))
      await Promise.all([page.waitForEvent('load'), page.keyboard.press('Control+r')])
      await expect.poll(() => page.evaluate(() => 'isOld' in window)).toBe(false)
      await expect(page.locator('[data-pad=micall]')).toBeVisible()
    }
  })
})

test.describe('自訂按鈕', () => {
  test('按一下切換的按鈕_按住不放只算一次', async ({ page }) => {
    await assign(page, 'micall', 'KeyG')
    for (let count = 0; count < 4; count++) await page.keyboard.down('g')
    expect(await isMuted(page, 'f1')).toBe(true)
    await page.keyboard.up('g')
    expect(await isMuted(page, 'f1')).toBe(true)
    await page.keyboard.press('g')
    expect(await isMuted(page, 'f1')).toBe(false)
  })

  test('要再按一次確認_第一次只提示，看不到按鈕時改在狀態列提示，再按一次才執行', async ({ panel, page }) => {
    await assign(page, 'restart', 'KeyG')
    await page.evaluate(() => window.panel.fold('pads', true))
    await expect(panel.pad('restart')).toBeHidden()
    // 按住不放不算再按一次
    for (let count = 0; count < 3; count++) await page.keyboard.down('g')
    await page.keyboard.up('g')
    await expect(page.getByText('再按一次確認「重啟 Matrix 音訊」')).toBeVisible()
    await page.evaluate(() => window.panel.fold('pads', false))
    await expect(panel.pad('restart')).toHaveText('再按一次確認')
    await expect(page.getByRole('img', { name: 'Matrix 已連線' })).toBeVisible()
    await page.keyboard.press('g')
    await expect(page.getByRole('img', { name: 'Matrix 重新連線中…' })).toBeVisible()
  })

  test('從選單選的多選項按鈕_打開選單，再按一次關閉', async ({ panel, page }) => {
    await assign(page, 'listen', 'KeyL')
    await page.evaluate(() => window.panel.fold('pads', true))
    await page.keyboard.press('l')
    await expect(page.getByRole('menu')).toBeVisible()
    await expect(panel.pad('listen')).toBeVisible()
    await page.keyboard.press('l')
    await expect(page.getByRole('menu')).toHaveCount(0)
  })

  test('依序換的多選項按鈕_換到下一個', async ({ panel, page }) => {
    await page.evaluate(() => window.panel.editor.updatePad('listen', { function: { type: 'choose', next: true, choices: [
      { name: '一', function: { type: 'set', until: 'stay', items: [{ faders: ['f1'], db: -10 }] } },
      { name: '二', function: { type: 'set', until: 'stay', items: [{ faders: ['f1'], db: -20 }] } },
    ] } }))
    await assign(page, 'listen', 'KeyL')
    await page.keyboard.press('l')
    await expect.poll(() => panel.coreLevel('f1')).toBe(-10)
    await page.keyboard.press('l')
    await expect.poll(() => panel.coreLevel('f1')).toBe(-20)
  })

  test('推桿有焦點時按 Page Up_使用者指定的優先，沒有指定的仍由推桿處理', async ({ panel, page }) => {
    await assign(page, 'micall', 'PageUp')
    await panel.slider('f2').focus()
    const before = await panel.coreLevel('f2')
    await page.keyboard.press('PageUp')
    expect(await isMuted(page, 'f1')).toBe(true)
    expect(await panel.coreLevel('f2')).toBe(before)
    await page.keyboard.press('ArrowUp')
    // 剛才的 Page Up 沒有調整，所以只多一格
    await expect.poll(() => panel.coreLevel('f2')).toBe(Number(before) + 1)
  })

  test('輸入法開著或換了鍵盤配置_同一個位置仍然有效', async ({ page }) => {
    await assign(page, 'micall', 'KeyG')
    await page.evaluate(() => document.body.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyG', key: 'Process', keyCode: 229, bubbles: true })))
    expect(await isMuted(page, 'f1')).toBe(true)
  })
})

test.describe('按住的按鈕', () => {
  test.beforeEach(({ page }) => addTalk(page, 'Ctrl+Alt+KeyG'))

  const hold = async (page: Page) => {
    await page.keyboard.down('Control')
    await page.keyboard.down('Alt')
    for (let count = 0; count < 3; count++) await page.keyboard.down('g')
    await expect.poll(() => isMuted(page, 'f9')).toBe(false)
  }
  const released = (page: Page) => expect.poll(() => isMuted(page, 'f9')).toBe(true)

  for (const key of ['g', 'Control', 'Alt']) {
    test(`放開 ${key}_立刻放開`, async ({ page }) => {
      await hold(page)
      await page.keyboard.up(key)
      await released(page)
    })
  }

  test('另外按下別的按鍵_仍然按著', async ({ page }) => {
    await hold(page)
    await page.keyboard.press('Shift')
    expect(await isMuted(page, 'f9')).toBe(false)
  })

  for (const [name, act] of [
    ['視窗失去焦點', () => window.dispatchEvent(new Event('blur'))],
    ['視窗隱藏', () => {
      Object.defineProperty(document, 'hidden', { value: true, configurable: true })
      document.dispatchEvent(new Event('visibilitychange'))
    }],
    ['改掉快捷鍵', () => void window.fakeCore.request('shortcut.set', { id: 'talk', keys: 'KeyH' })],
    ['清除快捷鍵', () => void window.fakeCore.request('shortcut.set', { id: 'talk', keys: null })],
    ['被別的按鈕換走', () => void window.fakeCore.request('shortcut.set', { id: 'micall', keys: 'Ctrl+Alt+KeyG', replace: true })],
    ['刪除按鈕', () => void window.fakeCore.request('pad.remove', { id: 'talk' })],
    ['開始編輯版面', () => window.panel.editor.enter()],
  ] satisfies [string, () => void][]) {
    test(`${name}_立刻放開`, async ({ page }) => {
      await hold(page)
      await page.evaluate(act)
      await released(page)
    })
  }

  test('打開設定_立刻放開', async ({ page }) => {
    await hold(page)
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await released(page)
  })
})

test.describe('不作用的時候', () => {
  test.beforeEach(async ({ page }) => {
    await assign(page, 'micall', 'KeyG')
    await assign(page, 'mute', 'KeyM')
    await assign(page, 'layout2', 'Digit2')
  })

  /** 在看不到的地方不能改音量或版面。 */
  async function nothingHappens(page: Page) {
    const sent = await recordRequests(page)
    for (const key of ['g', 'm', '2', 'Control+z']) await page.keyboard.press(key)
    expect(await changesOf(sent)).toEqual([])
  }

  test('正在輸入數值_照常輸入，不作用', async ({ panel, page }) => {
    await panel.level('f1').click()
    await panel.level('f1').fill('')
    const sent = await recordRequests(page)
    await page.keyboard.type('-2')
    await expect(panel.level('f1')).toHaveValue('-2')
    await page.keyboard.press('g')
    expect(await changesOf(sent)).toEqual([])
    expect(await isMuted(page, 'f1')).toBe(false)
  })

  test('設定頁開著_不作用', async ({ page }) => {
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await expect(settingsPage(page)).toBeVisible()
    await nothingHappens(page)
  })

  test('編輯版面時開著設定頁_Ctrl+Z 不復原看不到的修改', async ({ panel, page }) => {
    await panel.startEditing()
    await panel.pad('micall').press('ArrowDown')
    await expect.poll(async () => (await panel.core()).undoSteps).toBe(1)
    await page.evaluate(() => window.panel.editor.select(null))
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await nothingHappens(page)
    expect((await panel.core()).undoSteps).toBe(1)
  })

  test('右鍵選單開著_不作用', async ({ panel, page }) => {
    await panel.channel('f1').locator('.title').last().click({ button: 'right' })
    await expect(page.getByRole('menu')).toBeVisible()
    await nothingHappens(page)
  })

  test('訊息面板開著_不作用', async ({ page }) => {
    await page.locator('[data-opens=messages]').click()
    await nothingHappens(page)
  })

  test('排法面板開著_看得到推桿，所以仍然有作用', async ({ page }) => {
    await openLayouts(page)
    await page.keyboard.press('g')
    expect(await isMuted(page, 'f1')).toBe(true)
  })

  test('編輯版面時_按鈕與靜音不作用', async ({ panel, page }) => {
    await panel.startEditing()
    await panel.channel('f1').hover()
    const sent = await recordRequests(page)
    for (const key of ['g', 'm']) await page.keyboard.press(key)
    expect(await changesOf(sent)).toEqual([])
  })
})

test('刪除有快捷鍵的按鈕再復原_按鍵已經給別人用時留空並說明', async ({ panel, page }) => {
  await assign(page, 'micall', 'KeyG')
  await panel.startEditing()
  await panel.pad('micall').click()
  await panel.inspector().getByRole('button', { name: '刪除按鈕' }).click()
  await panel.inspector().getByRole('button', { name: '復原' }).click()
  await expect.poll(async () => (await panel.core()).pads.micall?.shortcut?.keys).toBe('KeyG')
  await panel.inspector().getByRole('button', { name: '刪除按鈕' }).click()
  await assign(page, 'outall', 'KeyG')
  await panel.inspector().getByRole('button', { name: '復原' }).click()
  await expect(panel.pad('micall')).toBeVisible()
  const { pads } = await panel.core()
  expect([pads.micall.shortcut, pads.outall.shortcut?.keys]).toEqual([null, 'KeyG'])
  await page.locator('[data-opens=messages]').click()
  await expect(page.getByText('有快捷鍵沒有恢復')).toBeVisible()
})

test.describe('在其他程式中也有效', () => {
  const assignGlobal = (page: Page, id: string, keys: string) =>
    page.evaluate((params) => window.fakeCore.request('shortcut.set', params), { id, keys, global: true })
  /** 主程式收到按鍵後通知畫面；`opens` 是同時叫出了視窗。 */
  const press = (page: Page, id: string, opens: boolean) =>
    page.evaluate(([one, shows]) => window.fakeCore.pressElsewhere(one, shows), [id, opens] as const)
  const settingsPage = (page: Page) => page.getByRole('tabpanel')

  test('開啟設定與編輯版面_原本就開著時不會反而關掉', async ({ page }) => {
    await assignGlobal(page, 'settings', 'F13')
    await assignGlobal(page, 'edit', 'F14')
    for (let count = 0; count < 2; count++) {
      await press(page, 'settings', true)
      await expect(settingsPage(page)).toBeVisible()
    }
    for (let count = 0; count < 2; count++) {
      await press(page, 'edit', true)
      await expect(settingsPage(page)).toHaveCount(0)
      expect(await isEditing(page)).toBe(true)
    }
    // 正在使用 SoundFader 時，和視窗內的快捷鍵相同
    await press(page, 'edit', false)
    expect(await isEditing(page)).toBe(false)
  })

  test('視窗縮在系統匣時切換排法_直接切換', async ({ page }) => {
    await assignGlobal(page, 'layout2', 'F13')
    const [, second] = await layouts(page)
    await page.evaluate(() => {
      Object.defineProperty(document, 'hidden', { value: true, configurable: true })
      document.dispatchEvent(new Event('visibilitychange'))
    })
    await press(page, 'layout2', false)
    await expect.poll(async () => (await settings(page)).layout).toBe(second)
  })

  test('設定頁開著或正在輸入文字_不切換看不到的排法', async ({ panel, page }) => {
    await assignGlobal(page, 'layout2', 'F13')
    const { layout } = await settings(page)
    await panel.level('f1').click()
    await press(page, 'layout2', false)
    expect((await settings(page)).layout).toBe(layout)
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await press(page, 'layout2', false)
    expect((await settings(page)).layout).toBe(layout)
  })
})

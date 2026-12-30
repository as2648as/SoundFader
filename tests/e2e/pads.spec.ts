/** 自訂按鈕：按下就執行、放開、選單、等待與再按一次確認。編輯按鈕見 edit-pads.spec.ts。 */
import type { Page } from '@playwright/test'
import type { Fn } from '../../ui/state/api.ts'
import { expect, holdKey, painted, recordRequests, test, type PanelPage } from './fixtures.ts'

/** 加入一顆按鈕，放在第二列。 */
const add = (page: Page, text: string, fn: Fn) =>
  page.evaluate(async ([name, wanted]) => (await window.fakeCore.request('pad.add', { x: 0, y: 1, w: 2, h: 1, text: name, function: wanted })).id, [text, fn] as const)

/** 送出的按下、放開與關閉。 */
const presses = async (sent: Awaited<ReturnType<typeof recordRequests>>) =>
  (await sent.jsonValue())
    .filter(({ method }) => method.startsWith('pad.'))
    .map(({ method, params }) => [method.slice(4), ...((params as { at?: number[] }).at ? [(params as { at: number[] }).at] : [])])

const choice = (page: Page, name: string) => page.getByRole('menuitemradio', { name })
const mute = (panel: PanelPage, id: string) => panel.channel(id).getByRole('button', { name: '靜音' })
const quiet = (db: number): Fn => ({ type: 'set', until: 'stay', items: [{ faders: ['dac'], db }] })

test.describe('按下與放開', () => {
  test('按下就執行，放開只通知；每種功能都一樣', async ({ panel, page }) => {
    const sent = await recordRequests(page)
    await panel.pad('micall').hover()
    await page.mouse.down()
    await expect(mute(panel, 'f1')).toHaveAttribute('aria-pressed', 'true')
    expect(await presses(sent)).toEqual([['press']])
    // 滑出後放開也收得到，而且不會取消
    await page.mouse.move(5, 5)
    await page.mouse.up()
    await expect.poll(() => presses(sent)).toEqual([['press'], ['release']])
    await expect(mute(panel, 'f1')).toHaveAttribute('aria-pressed', 'true')
  })

  test('只送出點擊的來源_當成按下後馬上放開；滑鼠的點擊不再執行一次', async ({ panel, page }) => {
    const sent = await recordRequests(page)
    await panel.pad('micall').evaluate((pad: HTMLElement) => pad.click())
    await expect(panel.pad('micall')).toHaveAttribute('aria-pressed', 'true')
    expect(await presses(sent)).toEqual([['press'], ['release']])
    await panel.pad('micall').click()
    await expect(panel.pad('micall')).toHaveAttribute('aria-pressed', 'false')
    expect(await presses(sent)).toHaveLength(4)
  })

  test('按住 Enter_只按一次，放開後才通知', async ({ panel, page }) => {
    const sent = await recordRequests(page)
    await panel.pad('micall').focus()
    await holdKey(page, 'Enter')
    expect(await presses(sent)).toEqual([['press']])
    await page.keyboard.up('Enter')
    expect(await presses(sent)).toEqual([['press'], ['release']])
    await expect(panel.pad('micall')).toHaveAttribute('aria-pressed', 'true')
  })

  for (const [when, leave] of [
    ['視窗失去焦點', () => void window.dispatchEvent(new Event('blur'))],
    ['進入編輯版面', () => window.panel.editor.enter()],
    ['軟體離線', () => window.fakeCore.setOffline(true)],
    ['按鈕被刪除', () => void window.fakeCore.request('pad.remove', { id: 'talk' })],
  ] as const) {
    test(`按住時${when}_馬上放開，之後的放開不再送出`, async ({ panel, page }) => {
      await page.evaluate(() => window.fakeCore.addTalkPad())
      const sent = await recordRequests(page)
      await panel.pad('talk').hover()
      await page.mouse.down()
      await expect(panel.pad('talk')).toHaveAttribute('aria-pressed', 'true')
      await page.evaluate(leave)
      await expect.poll(async () => (await presses(sent)).filter(([name]) => name === 'release')).toHaveLength(1)
      await page.mouse.up()
      await painted(page)
      expect((await presses(sent)).filter(([name]) => name === 'release')).toHaveLength(1)
    })
  }

  test('含有靜音時亮紅色，不會亮的功能沒有按下的狀態', async ({ panel, page }) => {
    await panel.pad('micall').click()
    await expect(panel.pad('micall')).toHaveClass(/mutes/)
    await expect(panel.pad('restart')).not.toHaveAttribute('aria-pressed', /.*/)
    const id = await add(page, '小聲', { type: 'set', until: 'press', items: [{ faders: ['dac'], db: -20 }] })
    await panel.pad(id).click()
    await expect(panel.pad(id)).toHaveAttribute('aria-pressed', 'true')
    await expect(panel.pad(id)).not.toHaveClass(/mutes/)
  })
})

test.describe('選單', () => {
  test('按下就開啟並停在目前的項目，再按下一項就執行並關閉，焦點回到按鈕', async ({ panel, page }) => {
    const sent = await recordRequests(page)
    await panel.pad('listen').hover()
    await page.mouse.down()
    await expect(choice(page, '日常')).toBeFocused()
    await expect(panel.pad('listen')).toHaveAttribute('aria-expanded', 'true')
    // 還沒有選，所以不亮燈
    await expect(panel.pad('listen')).toHaveClass(/none/)
    await page.mouse.up()
    await expect(choice(page, '夜間')).toBeVisible()
    await choice(page, '夜間').hover()
    await page.mouse.down()
    await expect(panel.level('dac')).toHaveValue('-20.0')
    await page.mouse.up()
    await expect(page.getByRole('menu')).toHaveCount(0)
    await expect(panel.pad('listen')).toContainText('夜間')
    await expect(panel.pad('listen')).toBeFocused()
    expect(await presses(sent)).toEqual([['press'], ['release'], ['press', [2]], ['release']])
    // 選單下面的推桿沒有跟著被點到
    expect((await panel.core()).faders.dac.mute).toBe(false)
  })

  for (const [how, close] of [
    ['按 Esc', (page: Page) => page.keyboard.press('Escape')],
    ['點其他地方', (page: Page) => page.locator('header').click({ position: { x: 200, y: 10 } })],
    ['視窗失去焦點', (page: Page) => page.evaluate(() => window.dispatchEvent(new Event('blur')))],
    ['進入編輯版面', (page: Page) => page.evaluate(() => window.panel.editor.enter())],
    ['開啟設定', (page: Page) => page.getByRole('button', { name: '設定', exact: true }).click()],
  ] as const) {
    test(`${how}_關閉選單並告訴核心沒有選`, async ({ panel, page }) => {
      const sent = await recordRequests(page)
      await panel.pad('listen').click()
      await expect(page.getByRole('menu')).toBeVisible()
      await close(page)
      await expect(page.getByRole('menu')).toHaveCount(0)
      expect(await presses(sent)).toEqual([['press'], ['release'], ['close']])
      expect((await panel.core()).pads.listen.menu).toBeNull()
    })
  }

  test('再按一次按鈕_關閉選單；按另一顆時換成它的選單', async ({ panel, page }) => {
    const id = await add(page, '另一個', { type: 'choose', choices: [{ name: '甲', function: quiet(-10) }] })
    await panel.pad('listen').click()
    await panel.pad('listen').click()
    await expect(page.getByRole('menu')).toHaveCount(0)
    await panel.pad('listen').click()
    await panel.pad(id).click()
    await expect(page.getByRole('menuitemradio')).toHaveText(['甲'])
    expect((await panel.core()).pads.listen.menu).toBeNull()
  })

  test('要確認的項目_只有那一項顯示再按一次，選單留著', async ({ panel, page }) => {
    const id = await add(page, '重啟', {
      type: 'choose',
      choices: [{ name: '小聲', function: quiet(-20) }, { name: '重新啟動', function: { type: 'command', command: 'matrix/restart' } }],
    })
    await panel.pad(id).click()
    await choice(page, '重新啟動').click()
    await expect(page.getByRole('menuitemradio')).toHaveText(['小聲', '再按一次確認'])
    await expect(panel.pad(id)).toContainText('重啟')
    expect(await page.evaluate(() => window.fakeCore.commands)).toEqual([])
    await choice(page, '再按一次確認').click()
    await expect(page.getByRole('menu')).toHaveCount(0)
    expect(await page.evaluate(() => window.fakeCore.commands)).toEqual(['matrix/restart'])
  })

  test('按住的項目_按著時有作用，放開後恢復', async ({ panel, page }) => {
    const id = await add(page, '監聽', {
      type: 'choose',
      choices: [{ name: '按住小聲', function: { type: 'set', until: 'release', items: [{ faders: ['dac'], db: -20 }] } }],
    })
    await panel.pad(id).click()
    await choice(page, '按住小聲').hover()
    await page.mouse.down()
    await expect(panel.level('dac')).toHaveValue('-20.0')
    await page.mouse.move(5, 5)
    await page.waitForTimeout(100)
    await expect(panel.level('dac')).toHaveValue('-20.0')
    await page.mouse.up()
    await expect(panel.level('dac')).toHaveValue('0.0')
    await expect(page.getByRole('menu')).toHaveCount(0)
  })

  test('選項裡還有選單_換成裡面的清單，放開時不會多選一次', async ({ panel, page }) => {
    const id = await add(page, '兩層', {
      type: 'choose',
      choices: [{ name: '更多', function: { type: 'choose', choices: [{ name: '小聲', function: quiet(-20) }, { name: '大聲', function: quiet(6) }] } }],
    })
    await panel.pad(id).click()
    await choice(page, '更多').click()
    await expect(page.getByRole('menuitemradio')).toHaveText(['小聲', '大聲'])
    await expect(panel.level('dac')).toHaveValue('0.0')
    await page.keyboard.press('ArrowDown')
    await page.keyboard.press('Enter')
    await expect(panel.level('dac')).toHaveValue('+6.0')
    await expect(page.getByRole('menu')).toHaveCount(0)
  })
})

test.describe('等一段時間', () => {
  const later: Fn = { type: 'sequence', steps: [quiet(-20), { type: 'wait', seconds: 90 }, { type: 'set', until: 'stay', items: [{ faders: ['dac'], mute: true }] }] }

  test('倒數顯示還剩多久，時間到才做下一步', async ({ panel, page }) => {
    await page.clock.install()
    const id = await add(page, '睡前', later)
    await panel.pad(id).click()
    await expect(panel.level('dac')).toHaveValue('-20.0')
    await expect(panel.pad(id)).toContainText('還有 1:30')
    await expect(panel.pad(id)).toHaveAttribute('title', '睡前\n再按一次就停止')
    await page.clock.runFor(31_000)
    await expect(panel.pad(id)).toContainText('還有 0:59')
    expect((await panel.core()).faders.dac.mute).toBe(false)
    await page.clock.runFor(60_000)
    await expect(panel.pad(id)).toHaveText('睡前')
    expect((await panel.core()).faders.dac.mute).toBe(true)
  })

  test('等待時再按一次_停止倒數，後面的步驟不執行', async ({ panel, page }) => {
    await page.clock.install()
    const id = await add(page, '睡前', later)
    await panel.pad(id).click()
    await expect(panel.pad(id)).toContainText('還有')
    await panel.pad(id).click()
    await expect(panel.pad(id)).toHaveText('睡前')
    await page.clock.runFor(100_000)
    const { dac } = (await panel.core()).faders
    expect([dac.db, dac.mute]).toEqual([-20, false])
  })
})

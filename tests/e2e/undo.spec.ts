import type { Page } from '@playwright/test'
import { arranged, card, chooseLayout, drag, expect, grip, openLayouts, outputButton, overview, painted, places, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const undoButton = (page: Page) => page.getByRole('button', { name: '復原上一步 (Ctrl+Z)' })
const steps = (page: Page) => page.evaluate(async () => (await window.fakeCore.request('state.get', {})).undoSteps)
const order = (page: Page) =>
  page.locator('[data-channel]').evaluateAll((channels) => channels.map((one) => (one as HTMLElement).dataset.channel))
/** 焦點在哪裡；掉到頁面外時是 BODY。 */
const focused = (page: Page) => page.evaluate(() => document.activeElement!.tagName)

test('自由擺放時拖曳與縮放群組_各算一步，按 Ctrl+Z 逐步回到原位', async ({ panel, page }) => {
  await overview(page, 'horizontal')
  await chooseLayout(page, 'grid')
  await panel.startEditing()
  await expect(undoButton(page)).toBeDisabled()
  const start = await places(page)
  await drag(page, grip(page, 'dac'), 260, 180)
  expect(await steps(page)).toBe(0)
  await page.mouse.up()
  const moved = await places(page)
  expect(moved).not.toEqual(start)
  expect(await steps(page)).toBe(1)
  await grip(page, 'dac').press('Shift+ArrowRight')
  await expect.poll(() => places(page)).not.toEqual(moved)
  expect(await steps(page)).toBe(2)

  // 拖曳到一半不能復原
  await drag(page, grip(page, 'dac'), 60, 0)
  await page.keyboard.press('Control+z')
  expect(await steps(page)).toBe(2)
  await page.keyboard.press('Escape')
  await page.mouse.up()

  await page.keyboard.press('Control+z')
  await expect.poll(() => places(page)).toEqual(moved)
  await page.keyboard.press('Control+z')
  await expect.poll(() => places(page)).toEqual(start)
  await expect(undoButton(page)).toBeDisabled()
})

test('編輯中換排法、方向、折疊其他群組_每個動作一步並依序復原', async ({ panel, page }) => {
  await overview(page, 'horizontal')
  await panel.startEditing()
  const start = await places(page)
  const popup = await openLayouts(page)
  await popup.getByRole('button', { name: '自由擺放', exact: true }).click()
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: '直向', exact: true }).click()
  await arranged(page)
  await card(page, 'dac').locator('h3').click({ button: 'right' })
  await page.getByRole('menuitem', { name: '收合其他輸出' }).click()
  const folded = () => page.evaluate(async () => Object.values((await window.fakeCore.request('state.get', {})).groups).filter((group) => group.folded).length)
  expect(await folded()).toBe(3)
  expect(await steps(page)).toBe(3)
  await undoButton(page).click()
  expect(await folded()).toBe(0)
  await undoButton(page).click()
  await expect(page.getByRole('button', { name: '橫向', exact: true })).toHaveAttribute('aria-pressed', 'true')
  await undoButton(page).click()
  await expect.poll(() => places(page)).toEqual(start)
})

test('拖曳推桿後復原_回到原位；拖回原位不算一步', async ({ panel, page }) => {
  // 鎖定的推桿在畫面上的順序，和核心存的順序不同
  await page.evaluate(async () => {
    await window.panel.editor.updateFader('f2', { locked: true })
    await window.panel.editor.setHidden('f1', true)
  })
  await panel.startEditing()
  const start = await order(page)
  const handle = panel.channel('f3').getByRole('button', { name: /調整順序/ })
  await drag(page, handle, 300, 0)
  await page.mouse.up()
  expect(await order(page)).not.toEqual(start)
  await page.keyboard.press('Control+z')
  await expect.poll(() => order(page)).toEqual(start)
  await drag(page, handle, 300, 0)
  await page.mouse.move(0, 400)
  await page.mouse.up()
  expect(await order(page)).toEqual(start)
  expect(await steps(page)).toBe(0)
})

test('輸入名稱與選顏色_各自合併成一步，輸入框內的 Ctrl+Z 只復原文字', async ({ panel, page }) => {
  await panel.startEditing()
  await panel.editChannel('f1')
  await panel.inspector().getByRole('checkbox', { name: '在主畫面顯示' }).uncheck()
  const name = panel.inspector().getByRole('textbox', { name: '名稱與顏色' })
  await name.click()
  await name.press('End')
  await name.pressSequentially('一二三')
  expect(await steps(page)).toBe(2)
  await name.press('Control+z')
  await expect(name).not.toHaveValue('麥克風一二三')
  expect((await panel.core()).faders.f1.hidden).toBe(true)
  await name.fill('通話')

  // 顏色選擇器拖動時連續送出
  await panel.inspector().getByLabel('顏色', { exact: true }).evaluate((input: HTMLInputElement) => {
    input.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))
    dispatchEvent(new PointerEvent('pointerup'))
    for (const color of ['#110000', '#220000', '#330000']) {
      input.value = color
      input.dispatchEvent(new Event('input', { bubbles: true }))
    }
  })
  await expect(panel.channel('f1')).toHaveCSS('--channel', '#330000')
  expect(await steps(page)).toBe(3)
  await undoButton(page).click()
  await expect(panel.channel('f1')).not.toHaveCSS('--channel', '#330000')
  await expect(name).toHaveValue('通話')
  await undoButton(page).click()
  await expect(name).toHaveValue('麥克風')
  await undoButton(page).click()
  expect((await panel.core()).faders.f1.hidden).toBe(false)
})

test('刪除推桿、調過別支的音量再復原_音量不變，側欄關閉且焦點還在畫面上', async ({ panel, page }) => {
  // 只有軟體裡已經中斷的才能刪除
  await page.evaluate(() => window.fakeCore.unlink('f2'))
  await panel.startEditing()
  await panel.editChannel('f2')
  await panel.inspector().getByRole('button', { name: '刪除' }).click()
  await expect(panel.inspector()).toContainText('已刪除')
  await page.evaluate(() => window.fakeCore.request('fader.set', { id: 'f1', db: -11 }))
  const level = await panel.coreLevel('f1')
  await undoButton(page).focus()
  await page.keyboard.press('Enter')
  await expect(panel.channel('f2')).toBeVisible()
  await expect(panel.inspector()).toHaveCount(0)
  expect(await panel.coreLevel('f1')).toBe(level)
  await expect(undoButton(page)).toBeDisabled()
  await painted(page)
  expect(await focused(page)).toBe('BUTTON')
  await expect(page.getByRole('button', { name: '完成' })).toBeFocused()
})

test('按側欄的復原後_同一筆不能再用 Ctrl+Z 復原', async ({ panel, page }) => {
  // 只有軟體裡已經中斷的才能刪除
  await page.evaluate(() => window.fakeCore.unlink('f2'))
  await panel.startEditing()
  await panel.editChannel('f2')
  await panel.inspector().getByRole('button', { name: '刪除' }).click()
  await panel.inspector().getByRole('button', { name: '復原' }).click()
  await expect(panel.channel('f2')).toBeVisible()
  await expect(undoButton(page)).toBeDisabled()
})

test('復原新增的按鈕_關閉它的編輯面板，焦點還在畫面上', async ({ panel, page }) => {
  await panel.startEditing()
  await page.locator('[data-cell]').first().click()
  await panel.inspector().getByRole('button', { name: /^記下目前的狀態/ }).click()
  const added = (await panel.core()).pads
  await expect(panel.inspector().getByRole('heading', { name: '按鈕設定' })).toBeVisible()
  await panel.inspector().getByRole('button', { name: '維持這樣', exact: true }).focus()
  await page.keyboard.press('Control+z')
  await expect(panel.inspector()).toHaveCount(0)
  const { pads, undoSteps } = await panel.core()
  expect([Object.keys(pads).length, undoSteps]).toEqual([Object.keys(added).length - 1, 0])
  await expect.poll(() => focused(page)).toBe('BUTTON')
})

test('改變的地方目前看不到_復原後切換過去', async ({ panel, page }) => {
  await panel.startEditing()
  await panel.editChannel('f1')
  await panel.inspector().getByRole('button', { name: '鎖定位置' }).click()
  await outputButton(page, '手機').click()
  await expect(outputButton(page, 'Topping DAC')).toHaveAttribute('aria-pressed', 'false')
  await page.keyboard.press('Control+z')
  await expect(outputButton(page, 'Topping DAC')).toHaveAttribute('aria-pressed', 'true')

  await page.getByRole('button', { name: '依序排列', exact: true }).click()
  await card(page, 'win').locator('h3').click({ button: 'right' })
  await page.getByRole('menuitem', { name: '收合輸出' }).click()
  await page.getByRole('button', { name: '清單', exact: true }).click()
  await expect(card(page, 'win')).toHaveCount(0)
  // 換排法本身是一步，先換回看得到折疊的排法
  await page.keyboard.press('Control+z')
  await expect(card(page, 'win')).toBeVisible()
  expect((await panel.core()).groups.win.folded).toBe(true)
  await page.keyboard.press('Control+z')
  await expect.poll(async () => (await panel.core()).groups.win.folded).toBe(false)
  await expect(card(page, 'win')).toBeVisible()
  expect((await panel.core()).groups.win.folded).toBe(false)
})

test('開著對話框時_Ctrl+Z 沒有作用', async ({ panel, page }) => {
  // 關閉時縮到系統匣，第一次才有說明的對話框
  await page.evaluate(() => window.panel.updateSettings({ closeToTray: true }))
  await panel.startEditing()
  await panel.editChannel('f1')
  await panel.inspector().getByRole('button', { name: '鎖定位置' }).click()
  await page.getByTitle('關閉', { exact: true }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Control+z')
  expect(await steps(page)).toBe(1)
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await page.keyboard.press('Control+z')
  await expect.poll(() => steps(page)).toBe(0)
})

test('按完成離開編輯後_Ctrl+Z 沒有作用；再進編輯可以逐步退回，期間調過的音量與靜音不變', async ({ panel, page }) => {
  // 只有軟體裡已經中斷的才能刪除
  await page.evaluate(() => window.fakeCore.unlink('f2'))
  await panel.startEditing()
  await panel.editChannel('f1')
  await panel.inspector().getByRole('button', { name: '鎖定位置' }).click()
  await panel.editChannel('f2')
  await panel.inspector().getByRole('button', { name: '刪除' }).click()
  await page.getByRole('button', { name: '完成' }).click()
  await page.keyboard.press('Control+z')
  await expect(panel.channel('f2')).toHaveCount(0)
  await panel.slider('f1').press('ArrowUp')
  await panel.channel('f1').getByRole('button', { name: '靜音' }).click()
  await expect.poll(() => panel.coreLevel('f1')).toBe(-11)

  await panel.startEditing()
  await undoButton(page).click()
  await expect(panel.channel('f2')).toBeVisible()
  await undoButton(page).click()
  await expect(undoButton(page)).toBeDisabled()
  const { slot, db, mute } = (await panel.core()).faders.f1
  expect([slot, db, mute]).toEqual([null, -11, true])
})

test('原本的位置被別處使用_說明原因，再按一次退回更早的', async ({ panel, page }) => {
  await panel.startEditing()
  await panel.editChannel('f1')
  await panel.inspector().getByRole('button', { name: '鎖定位置' }).click()
  await page.getByRole('button', { name: '在這一格新增按鈕 (1, 2)' }).click()
  await panel.inspector().getByRole('button', { name: /^靜音/ }).click()
  await panel.inspector().getByRole('button', { name: '刪除按鈕' }).click()
  await expect(panel.inspector()).toContainText('已刪除')
  // 別處在同一格放了按鈕
  await page.evaluate(() => window.fakeCore.addTalkPad())
  await undoButton(page).click()
  await expect(page.getByRole('status')).toContainText('已經被使用')
  await undoButton(page).click()
  expect((await panel.core()).faders.f1.slot).toBeNull()
  expect(await steps(page)).toBe(1)
})

for (const language of ['zh-TW', 'zh-CN', 'ja', 'en'] as const) {
  for (const width of [400, 440, 520, 600, 760]) {
    for (const view of ['single', 'overview'] as const) {
      test(`${language} ${width} 寬 ${view} 編輯中_工具列的按鈕都看得到`, async ({ page }) => {
        await page.setViewportSize({ width, height: 520 })
        await page.evaluate(([l, v]) => {
          window.fakeCore.setWindows(true)
          window.panel.updateSettings({ language: l })
          window.useView(v)
          window.panel.editor.enter()
        }, [language, view] as const)
        await painted(page)
        await expect(page.locator('[data-undo]')).toBeInViewport({ ratio: 1 })
        const hidden = await page.locator('footer').evaluate((footer) => footer.scrollWidth - footer.clientWidth)
        expect(hidden).toBeLessThanOrEqual(0)
      })
    }
  }
}

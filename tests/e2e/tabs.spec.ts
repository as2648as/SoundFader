/** 內建的「分頁」：上面一排分頁，一次看一個輸出。 */
import type { Page } from '@playwright/test'
import { expect, test } from './fixtures.ts'

test.use({ viewport: { width: 620, height: 520 } })

const bar = (page: Page) => page.getByRole('tablist')
const tab = (page: Page, id: string) => page.locator(`[role=tab][data-output=${id}]`)

test.beforeEach(async ({ page }) => {
  await page.evaluate(() => window.useLayout('tabs'))
  await expect(bar(page)).toBeVisible()
})

const addManyOutputs = (page: Page) =>
  page.evaluate(() => {
    window.fakeCore.addManyOutputs()
    window.panel.selectGroup('dac')
  })

test('按分頁或左右方向鍵_換成那個輸出，焦點跟著走並可以循環', async ({ panel, page }) => {
  await tab(page, 'win').click()
  await expect(panel.channel('f5')).toBeVisible()
  await expect(panel.channel('f1')).toHaveCount(0)
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('ArrowLeft')
  await expect(tab(page, 'phone')).toBeFocused()
  await expect(tab(page, 'phone')).toHaveAttribute('aria-selected', 'true')
  await expect(panel.channel('f11')).toBeVisible()
})

test('放不下_還有分頁的那一側淡出，滾輪可以捲動', async ({ page }) => {
  await addManyOutputs(page)
  await expect(bar(page)).toHaveAttribute('data-more-right')
  await expect(bar(page)).not.toHaveAttribute('data-more-left')
  await bar(page).hover()
  await page.mouse.wheel(0, 5000)
  await expect(bar(page)).toHaveAttribute('data-more-left')
  await expect(bar(page)).not.toHaveAttribute('data-more-right')
})

test('切換到看不見的分頁_自動捲進畫面', async ({ page }) => {
  await addManyOutputs(page)
  await expect(tab(page, 'ws5')).not.toBeInViewport()
  await page.evaluate(() => window.panel.selectGroup('ws5'))
  await expect(tab(page, 'ws5')).toBeInViewport({ ratio: 1 })
})

test('兩個插件都有輸出_中間以虛線分開', async ({ page }) => {
  await expect(bar(page).locator('.line')).toHaveCount(0)
  await addManyOutputs(page)
  await expect(bar(page).locator('.line')).toHaveCount(1)
  const [before, line, after] = await Promise.all(
    [tab(page, 'phone'), bar(page).locator('.line'), tab(page, 'ws')].map((one) => one.evaluate((element) => element.getBoundingClientRect().left)),
  )
  expect([before < line, line < after]).toEqual([true, true])
})

test('輸出靜音_分頁標示 M 並寫進無障礙名稱', async ({ page }) => {
  await expect(tab(page, 'win').getByText('M', { exact: true })).toHaveCount(0)
  await page.evaluate(() => window.panel.setMute('win', true))
  await expect(tab(page, 'win').getByText('M', { exact: true })).toBeVisible()
  await expect(tab(page, 'win')).toHaveAccessibleName('螢幕, 靜音中')
})

test('標題只顯示圖示_分頁沒有文字，但保留提示與無障礙名稱', async ({ page }) => {
  await expect(tab(page, 'dac')).toHaveText('Topping DAC')
  await expect(tab(page, 'dac').locator('svg')).toHaveCount(0)
  await page.evaluate(() => window.panel.look.setStyleOption('title', 'icon'))
  await expect(tab(page, 'dac').locator('svg')).toBeVisible()
  await expect(tab(page, 'dac')).toHaveText('')
  await expect(tab(page, 'dac')).toHaveAttribute('title', /Topping DAC/)
  await expect(tab(page, 'dac')).toHaveAccessibleName('Topping DAC')
})

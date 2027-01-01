/** 樣式的完整與精簡形式：樣式不會的由主程式補上。 */
import type { Page } from '@playwright/test'
import { plainView } from '../fixtures/plain-view.ts'
import { enableExternal } from './fake-layouts.ts'
import { plainCompact, plainStyle, styleModule, useExternalStyle } from './fake-styles.ts'
import { openWithViews } from './fake-views.ts'
import { expect, painted, test } from './fixtures.ts'
import { openPanel } from './setup.ts'

test.use({ viewport: { width: 1180, height: 800 } })

/** 排法在自己的元素裡放精簡形式，外面是會收到右鍵的一列。 */
async function placeCompact(page: Page, id: string) {
  await page.evaluate((fader) => {
    const row = document.createElement('div')
    row.id = 'row'
    Object.assign(row.style, { position: 'fixed', inset: '100px auto auto 400px', zIndex: '99', display: 'flex' })
    row.addEventListener('contextmenu', (event) => {
      event.preventDefault()
      row.dataset.menu = 'row'
    })
    document.getElementById('app')!.append(row)
    window.viewHost.parts.fader(row, { id: fader, place: 'compact' })
  }, id)
  await painted(page)
  return page.locator('#row')
}

test.describe('精簡形式', () => {
  test.beforeEach(({ page }) => openWithViews(page, plainView()))

  test('內建樣式_小旋鈕可以操作，指著時看得到數值', async ({ page, panel }) => {
    const row = await placeCompact(page, 'dac')
    const knob = row.getByRole('slider')
    expect(await knob.boundingBox()).toMatchObject({ width: 28, height: 28 })
    await expect(row.locator('output')).toBeHidden()
    const before = (await panel.coreLevel('dac')) as number
    await knob.hover()
    await expect(row.locator('output')).toBeVisible()
    await page.mouse.wheel(0, 100)
    await expect.poll(() => panel.coreLevel('dac')).toBe(before - 1)
    await knob.press('ArrowUp')
    await expect.poll(() => panel.coreLevel('dac')).toBe(before)
  })

  test('右鍵_留給排法的那一列，而且不會被當成主畫面的推桿', async ({ page }) => {
    const row = await placeCompact(page, 'dac')
    await row.getByRole('slider').click({ button: 'right' })
    await expect(row).toHaveAttribute('data-menu', 'row')
    await expect(page.getByRole('menu')).toHaveCount(0)
    await expect(row.locator('[data-channel]')).toHaveCount(0)
  })
})

test('只有精簡形式的樣式_主畫面用基本樣式，小空間用它自己的', async ({ page, panel }) => {
  const digits = plainStyle({ id: 'digits', more: plainCompact() }).replace('full:', 'unused:')
  await page.addInitScript({ content: `window.externalLayouts = [${plainView()}]; window.externalStyles = [${digits}]` })
  await openPanel(page)
  await enableExternal(page, 'layouts', 'styles')
  await page.evaluate(() => window.panel.updateSettings({ layout: 'external/plain', style: 'external/digits' }))
  await page.waitForFunction(() => !window.panel.look.layoutPending && !window.panel.look.stylePending)
  const row = await placeCompact(page, 'dac')
  await expect(row.locator('b')).toHaveText(/\d/)
  await page.evaluate(() => window.panel.updateSettings({ layout: 'soundfader.layouts/flow' }))
  await expect(panel.channel('f1').locator('.well .cap')).toBeVisible()
  expect((await panel.core()).settings.style).toBe('external/digits')
  await expect(page.locator('.notice')).toHaveCount(0)

  await page.getByRole('button', { name: '設定', exact: true }).click()
  await page.getByRole('tab', { name: '樣式', exact: true }).click()
  const pane = page.getByRole('tabpanel')
  await expect(pane.getByRole('group', { name: '樣式' }).locator('[aria-pressed=true]')).toContainText('只有精簡')
  await expect(pane).toContainText('主畫面的推桿使用「基本樣式」')
  // 預覽只有精簡形式
  await expect(pane.locator('.stage [data-channel]')).toHaveCount(0)
  await expect(pane.locator('.stage b')).toHaveText(/\d/)
})

test('不支援獨奏的樣式_獨奏中由主程式標出 S，按下就解除', async ({ page, panel }) => {
  const style = plainStyle().replace("solo: 'button'", "solo: 'none'")
  await useExternalStyle(page, styleModule(style), 'plain')
  const solo = panel.channel('f1').getByRole('button', { name: '獨奏' })
  await expect(solo).toHaveCount(0)
  await page.evaluate(() => window.fakeCore.request('fader.solo', { id: 'f1', solo: true }))
  await expect(solo).toHaveText('S')
  await expect(solo).toHaveAttribute('aria-pressed', 'true')
  await solo.click()
  await expect(solo).toHaveCount(0)
  expect((await panel.core()).faders.f1.solo).toBe(false)
})

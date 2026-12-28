import type { Page } from '@playwright/test'
import { expect, test } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

const openTheater = (page: Page) =>
  page.evaluate(() => {
    window.fakeCore.addSurround()
    window.panel.updateSettings({ meterChannels: 'split' })
    window.panel.selectGroup('theater')
  })

test('各聲道分開_每個有接線的聲道一條', async ({ panel, page }) => {
  await openTheater(page)
  const bars = (id: string) => panel.channel(id).locator('.bar')
  await expect(bars('s1')).toHaveCount(2)
  await expect(bars('s2')).toHaveCount(2)
  await expect(bars('theater')).toHaveCount(8)
  // 錄音有 8 個聲道，只接了前四個
  await page.evaluate(() => window.panel.selectGroup('recorder'))
  await expect(bars('recorder')).toHaveCount(4)
})

test('音量表太窄_多聲道自動合併成一條，變寬後再分開', async ({ panel, page }) => {
  await openTheater(page)
  const bars = panel.channel('s3').locator('.bar')
  await page.evaluate(() => window.panel.updateSettings({ faderStyle: 'meterFirst' }))
  await expect(bars).toHaveCount(6)
  await page.evaluate(() => window.panel.updateSettings({ faderStyle: 'split' }))
  await expect(bars).toHaveCount(1)
  await page.evaluate(() => window.panel.updateSettings({ faderStyle: 'meterFirst' }))
  await expect(bars).toHaveCount(6)
})

test('第三聲道以後過載_整支推桿變紅', async ({ panel, page }) => {
  await openTheater(page)
  await page.evaluate(() => {
    window.panel.updateSettings({ effects: 'subtle', meterChannels: 'merged' })
    window.fakeCore.holdLevels({ s3: [-30, -30, -30, -30, 1, -30], s4: Array(8).fill(-30) })
  })
  await expect(panel.channel('s3')).toHaveCSS('border-color', 'rgb(255, 93, 119)')
  await expect(panel.channel('s4')).not.toHaveCSS('border-color', 'rgb(255, 93, 119)')
})

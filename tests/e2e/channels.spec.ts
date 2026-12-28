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

test('新增推桿時選全部聲道_一對一接上，已有推桿的聲道不能再選', async ({ panel, page }) => {
  await openTheater(page)
  await page.evaluate(() => window.panel.selectGroup('recorder'))
  await panel.startEditing()
  await page.getByRole('button', { name: '新增推桿' }).click()
  const inspector = panel.inspector()

  // Film 的 3+4 已經有推桿
  await inspector.getByRole('button', { name: 'Film' }).click()
  await expect(inspector.getByRole('checkbox', { name: '「Film」的全部聲道' })).toBeDisabled()
  await inspector.getByRole('button', { name: 'Film' }).click()

  await inspector.getByRole('button', { name: 'Game' }).click()
  const all = inspector.getByRole('checkbox', { name: '「Game」的全部聲道 (1–8)' })
  await all.check()
  await expect(inspector.getByRole('textbox', { name: '3. 名稱' })).toHaveAttribute('placeholder', 'Game 1–8')
  await all.uncheck()
  await expect(inspector.getByRole('textbox', { name: '3. 名稱' })).toHaveAttribute('placeholder', 'Game')
  await all.check()
  await inspector.getByRole('button', { name: '加入' }).click()

  const added = Object.values((await panel.core()).faders).at(-1)!
  const pairs = ['1', '2', '3', '4', '5', '6', '7', '8'].map((id) => ({ from: id, to: id }))
  expect(added.routes).toEqual([{ source: 'game', channels: pairs }])
  await expect(panel.channel(added.id).locator('[data-title-text]')).toHaveText('Game 1–8')
})

test('變更來源時選全部聲道_套用後同一支推桿調整全部聲道', async ({ panel, page }) => {
  await openTheater(page)
  await page.evaluate(() => window.panel.selectGroup('recorder'))
  await panel.startEditing()
  await panel.editChannel('s6')
  const inspector = panel.inspector()
  await inspector.getByRole('button', { name: '變更來源' }).click()
  await inspector.getByRole('checkbox', { name: '「Film」的全部聲道 (1–6)' }).check()
  await inspector.getByRole('button', { name: '套用' }).click()
  await expect(panel.channel('s6').locator('[data-title-text]')).toHaveText('Film 1–6')
})

test('推桿超過上限的行程變淡_0 dB 的高度和其他推桿相同', async ({ panel, page }) => {
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.panel.updateSettings({ view: 'overview', layout: 'soundfader.layouts/pack', directions: { overview: 'vertical' } })
  })
  await page.setViewportSize({ width: 1600, height: 700 })
  /** 上緣與下緣在行程中的位置，0 是最上面。 */
  const at = (id: string, part: string) =>
    panel.channel(id).locator(part).evaluate((element) => {
      const track = element.closest('.track')!.getBoundingClientRect()
      const { top, bottom } = element.getBoundingClientRect()
      return [(top - track.top) / track.height, (bottom - track.top) / track.height]
    })
  await expect(panel.channel('f1').locator('.beyond')).toHaveCount(0)
  expect((await at('w1', '.zero'))[0]).toBeCloseTo((await at('f1', '.zero'))[0], 2)
  // 從最上面到 0 dB 為止
  const [top, bottom] = await at('w1', '.beyond')
  expect(top).toBeLessThanOrEqual(0)
  expect(bottom).toBeCloseTo((await at('w1', '.zero'))[0], 2)
  // 依上限判斷，不是只有某個插件
  await page.evaluate(() => window.fakeCore.setLimited(true))
  await expect(panel.channel('f1').locator('.beyond')).toHaveCount(1)
})

test('滑鼠移到音量_顯示軟體自己的百分比，沒有提供的只有操作說明', async ({ panel, page }) => {
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.panel.selectGroup('ws')
  })
  const hint = await panel.level('w1').getAttribute('title')
  expect(hint!.split('\n')[0]).toBe('Windows 音量 50%')
  await panel.slider('w1').press('0')
  await expect(panel.level('w1')).toHaveAttribute('title', /^Windows 音量 100%\n/)
  await expect(panel.level('w1')).toHaveValue('0.0')
  await page.evaluate(() => window.panel.selectGroup('dac'))
  await expect(panel.level('f1')).toHaveAttribute('title', hint!.split('\n')[1])
})

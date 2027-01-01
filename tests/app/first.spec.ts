/** 正式版第一次開啟：插件區沒有 Windows 音效，假的 Matrix 正在執行，所以看完教學就會提示。 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { World } from './app.ts'

let world: World
test.afterEach(() => world.close())

const tour = (page: Page) => page.locator('[data-tour-step]')
const rows = (page: Page) => page.locator('.list .row')
const saved = () => JSON.parse(readFileSync(path.join(world.data, 'settings.json'), 'utf8')) as { remembered: { seen: string[] }; plugins: string[] }

test('第一次開啟_直接進主畫面與教學，看完才提示 Matrix，加入後接通的推桿直接出現；視窗都留在系統匣', async () => {
  world = new World('first', true)
  const app = await world.open()
  await app.reload()
  await expect(tour(app.page)).toBeVisible()
  await expect(app.page.locator('.toast')).toHaveCount(0)
  await world.saved('settings.json', 'remembered')
  expect(saved().plugins).not.toContain('soundfader.matrix')
  await app.kill()

  // 教學還沒看完，再出現一次
  const again = await world.open()
  await expect(tour(again.page)).toBeVisible()
  await again.page.keyboard.press('Escape')
  await again.page.locator('.toast').getByRole('button', { name: '加入 Matrix' }).click()
  await expect(rows(again.page).nth(1)).toBeVisible()
  // 每個輸出都能靜音與調音量
  const count = await rows(again.page).count()
  await expect(rows(again.page).locator('.volume [role=slider]')).toHaveCount(count)
  await again.page.locator('.list [data-name][aria-label*="Studio DAC ASIO"]').click()
  await expect(again.page.locator('[data-channel]', { hasText: '總輸出' })).toBeVisible()
  await expect(again.page.locator('[data-channel]').nth(1)).toBeVisible()
  expect(again.errors).toEqual([])
  await expect.poll(() => saved().remembered.seen).toEqual(['tour'])
  await expect.poll(() => saved().plugins).toContain('soundfader.matrix')
  await again.kill()

  const last = await world.open()
  await expect(rows(last.page).nth(1)).toBeVisible()
  await expect(tour(last.page)).toHaveCount(0)
  // 插件區沒有 Windows 音效，所以會說明它沒有啟動；不會再提示 Matrix
  await expect(last.page.locator('.toast')).toContainText('Windows')
  await expect(last.page.getByRole('button', { name: '加入 Matrix' })).toHaveCount(0)
})

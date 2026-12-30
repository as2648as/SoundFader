/** Windows 關機時直接要求程式結束，不經過視窗的關閉按鈕。 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { expect, test } from '@playwright/test'
import { World } from './app.ts'

let world: World
test.afterEach(() => world.close())

const read = (file: string) => JSON.parse(readFileSync(path.join(world.data, file), 'utf8'))

test('Windows 關機_剛調整的音量有存檔，獨奏的靜音也解除', async () => {
  world = new World('end-session')
  const app = await world.open()
  const system = app.page.locator('[data-channel]', { hasText: 'Matrix In 1' })
  await system.getByRole('button', { name: '獨奏' }).click()
  await expect.poll(() => read('session.json').core.restore.length).toBeGreaterThan(0)
  const slider = system.getByRole('slider')
  const id = await system.getAttribute('data-channel')
  const end = await app.endSession()

  const sent = app.page.waitForResponse((response) => response.url().endsWith('/send'))
  await slider.press('ArrowDown')
  await sent
  const level = Number(await slider.getAttribute('aria-valuenow'))
  expect(read('layout.json').faders[id!].level.db).not.toBe(level)
  await end()

  expect(read('layout.json').faders[id!].level.db).toBe(level)
  expect(read('session.json').core.restore).toEqual([])
})

/** 正式版沒有主控台，畫面的例外只看得到紀錄檔。 */
import { readFileSync, readdirSync } from 'node:fs'
import path from 'node:path'
import { expect, test } from '@playwright/test'
import { World } from './app.ts'

let world: World
test.afterEach(() => world.close())

test('紀錄檔_寫下執行環境與畫面沒有處理的例外，沒有使用者名稱與路徑', async () => {
  world = new World('logs')
  const app = await world.open()
  await app.page.evaluate(() => {
    setTimeout(() => {
      throw new TypeError('畫面的例外')
    })
    void Promise.reject(new Error('沒有處理的 Promise'))
  })
  const folder = path.join(world.data, 'logs')
  const read = () => {
    const files = readdirSync(folder).filter((name) => /^soundfader\.\d/.test(name))
    return files.map((name) => readFileSync(path.join(folder, name), 'utf8')).join('')
  }
  await expect.poll(read).toContain('[page] 錯誤：Unhandled rejection: Error: 沒有處理的 Promise')
  await expect.poll(read).toContain('[page] 錯誤：TypeError: 畫面的例外')
  await app.quit()
  const text = read()
  expect(text).toMatch(/\[start\] SoundFader \d+\.\d+\.\d+ \([0-9a-f]{12}\)，免安裝版\n {4}Windows 1[01] .*WebView2 \d+/)
  expect(text).toContain('[soundfader.matrix] 已連線')
  expect(text).toContain('[app] 已結束')
  expect(text.toLowerCase()).not.toContain(process.env.USERNAME!.toLowerCase())
  expect(text).not.toMatch(/\b[a-z]:[\\/](?!\/)/i)
})

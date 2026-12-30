/** 第一次開啟：選插件、確認名稱與推桿。 */
import type { Page } from '@playwright/test'
import { expect, painted, recordRequests, test } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

const plugin = (page: Page, name: string) => page.getByRole('checkbox', { name, exact: true })
const button = (page: Page, name: string | RegExp) => page.getByRole('button', { name })
const row = (page: Page, id: string) => page.locator(`[data-setup-fader=${id}]`)
const source = (page: Page, name: string) => page.getByRole('textbox', { name: `來源名稱: ${name}` })
const output = (page: Page, name: string) => page.getByRole('textbox', { name: `輸出名稱: ${name}` })
const change = (page: Page, id: string, state: object) =>
  page.evaluate(([id, state]) => window.fakeCore.change('plugins', id, state), [id, state] as const)
const main = (page: Page) => page.locator('main')

/** 送出的完成內容。 */
const finished = async (sent: Awaited<ReturnType<typeof recordRequests>>) =>
  (await sent.jsonValue()).filter(({ method }) => method === 'setup.finish').map(({ params }) => params)

test.beforeEach(({ page }) => page.evaluate(() => window.fakeCore.startSetup()))

test('偵測到需要挑選的插件_預選它，離線後改選自動列出的，使用者改過後不再更動', async ({ page }) => {
  await expect(plugin(page, 'Matrix')).toBeChecked()
  await expect(plugin(page, 'Windows')).not.toBeChecked()
  await expect(button(page, '下一步')).toBeEnabled()
  await change(page, 'matrix', { state: 'offline' })
  await expect(plugin(page, 'Matrix')).not.toBeChecked()
  await expect(plugin(page, 'Windows')).toBeChecked()
  await expect(page.locator('[data-plugin=matrix]')).toContainText('請開啟 Matrix')
  await expect(button(page, '開始使用')).toBeEnabled()
  await change(page, 'matrix', { state: 'connected' })
  await expect(plugin(page, 'Matrix')).toBeChecked()

  await plugin(page, 'Windows').click()
  await change(page, 'matrix', { state: 'offline' })
  await expect(plugin(page, 'Matrix')).toBeChecked()
  await expect(button(page, '開始使用')).toBeEnabled()
  await change(page, 'matrix', { state: 'connected' })
  await expect(plugin(page, 'Windows')).toBeChecked()
  await expect(button(page, '下一步')).toBeEnabled()
})

test('沒有可用的插件或還不知道結果_不能繼續', async ({ page }) => {
  await plugin(page, 'Matrix').click()
  await expect(button(page, '開始使用')).toBeDisabled()
  await plugin(page, 'Matrix').click()
  await change(page, 'matrix', { state: 'offline' })
  await expect(button(page, '開始使用')).toBeDisabled()
  // 剛連線還沒收到清單，不知道要不要挑選
  await plugin(page, 'Windows').click()
  await expect(button(page, '開始使用')).toBeEnabled()
  await change(page, 'matrix', { state: 'connected', listed: false })
  await expect(button(page, /下一步|開始使用/)).toBeDisabled()
  await expect(page.locator('[data-plugin=matrix]')).toContainText('偵測中')
  await change(page, 'matrix', { listed: true })
  await expect(button(page, '下一步')).toBeEnabled()
})

test('只選自動列出的插件_沒有第二頁，直接進主畫面，另一個停用', async ({ page }) => {
  const sent = await recordRequests(page)
  await plugin(page, 'Windows').click()
  await plugin(page, 'Matrix').click()
  await expect(button(page, '先不建立')).toHaveCount(0)
  await button(page, '開始使用').click()
  await expect(main(page)).toBeVisible()
  expect(await finished(sent)).toEqual([{ plugins: ['windows'], faders: {}, names: {} }])
})

test('兩個都選_第二頁只列需要挑選的，註明其他的會自動出現', async ({ page }) => {
  await plugin(page, 'Windows').click()
  await button(page, '下一步').click()
  await expect(page.getByRole('heading', { name: '確認名稱與推桿' })).toBeFocused()
  await expect(page.getByText('Windows 的推桿會自動出現')).toBeVisible()
  await expect(page.getByText('先帶入 Matrix 裡設定的名稱')).toBeVisible()
  await expect(page.locator('[data-setup-output]')).toHaveCount(4)
  await expect(page.locator('[data-setup-fader]')).toHaveCount(13)
  await expect(page.getByText('Chrome')).toHaveCount(0)
})

test('改名與取消勾選_來源改一次套用到所有輸出，只送出改過的名稱與選的推桿，不送出音量', async ({ page }) => {
  const sent = await recordRequests(page)
  await button(page, '下一步').click()
  await expect(row(page, 'f1')).toContainText('-12.0 dB')
  await expect(row(page, 'f10')).toContainText('已靜音')
  await source(page, 'System').fill('系統')
  for (const id of ['f2', 'f6', 'f10', 'f11']) await expect(row(page, id)).toContainText('系統')
  await output(page, 'Topping DAC').fill('耳機')
  // 清空會恢復原本的名稱
  await source(page, 'Chat').fill(' ')
  await source(page, 'Chat').blur()
  await expect(source(page, 'Chat')).toHaveValue('Chat')
  for (const id of ['f1', 'f5', 'f6', 'f7', 'f8', 'f9', 'f10', 'f11', 'f12', 'f13']) await row(page, id).click()
  await button(page, '建立 3 支推桿').click()
  await expect(main(page)).toBeVisible()
  expect(await finished(sent)).toEqual([
    { plugins: ['matrix'], faders: { matrix: ['f2', 'f3', 'f4'] }, names: { dac: '耳機', f2: '系統' } },
  ])
  const methods = (await sent.jsonValue()).map(({ method }) => method)
  expect(methods.filter((method) => /^(fader|option|function|pad)\./.test(method))).toEqual([])
})

test('先不建立_只隱藏需要挑選的推桿，總輸出都還在；全部取消勾選時不能建立', async ({ page, panel }) => {
  await plugin(page, 'Windows').click()
  await button(page, '下一步').click()
  for (const box of await page.locator('[data-setup-fader] input').all()) await box.uncheck()
  await expect(button(page, '建立 0 支推桿')).toBeDisabled()
  await button(page, '先不建立').click()
  await expect(main(page)).toBeVisible()
  const { faders } = await panel.core()
  const all = Object.values(faders)
  const left = all.filter(({ master, hidden }) => !master && !hidden).map(({ plugin }) => plugin)
  expect(new Set(left)).toEqual(new Set(['windows']))
  // 總輸出沒有給使用者挑，所以都還在
  expect(all.filter(({ master, hidden }) => master && hidden)).toEqual([])
  const rows = page.locator('.list .row')
  await expect(rows.locator('.volume [role=slider]')).toHaveCount(await rows.count())
})

test('第二頁中途離線與恢復_更新狀態，保留輸入的名稱與勾選；返回再進來也一樣', async ({ page }) => {
  await button(page, '下一步').click()
  await source(page, 'System').fill('系統')
  await output(page, '螢幕').fill('主螢幕')
  await row(page, 'f1').click()
  await page.evaluate(() => window.fakeCore.setOffline(true))
  await expect(row(page, 'f2')).toContainText('離線')
  await page.evaluate(() => window.fakeCore.setStopped('win', true))
  await page.evaluate(() => window.fakeCore.setOffline(false))
  await expect(row(page, 'f2')).toContainText('-6.0 dB')
  await expect(row(page, 'f6')).toContainText('離線')
  await page.evaluate(() => window.fakeCore.setStopped('win', false))
  await button(page, '返回').click()
  await expect(plugin(page, 'Matrix')).toBeChecked()
  await button(page, '下一步').click()
  await expect(source(page, 'System')).toHaveValue('系統')
  await expect(output(page, '螢幕')).toHaveValue('主螢幕')
  await expect(row(page, 'f1').getByRole('checkbox')).not.toBeChecked()
  await expect(button(page, '建立 12 支推桿')).toBeEnabled()
})

test('還在尋找路由_說明正在尋找，找到前不能先不建立', async ({ page }) => {
  await change(page, 'matrix', { searching: true })
  await button(page, '下一步').click()
  await expect(page.getByText('正在尋找已接通的路由')).toBeVisible()
  await expect(button(page, '先不建立')).toBeDisabled()
  await change(page, 'matrix', { searching: false })
  await expect(page.getByText('正在尋找已接通的路由')).toHaveCount(0)
  await expect(button(page, '先不建立')).toBeEnabled()
})

test('外部插件_加入後要先同意才啟用並選取', async ({ page }) => {
  await page.evaluate(() => (window.fakeCore.chosenPlugin = 'Mixer'))
  await button(page, '加入外部插件').click()
  await plugin(page, 'Mixer').click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('請只啟用你信任的來源')
  await dialog.getByRole('button', { name: '取消' }).click()
  await expect(plugin(page, 'Mixer')).not.toBeChecked()
  await plugin(page, 'Mixer').click()
  await dialog.getByRole('button', { name: '啟用' }).click()
  await expect(plugin(page, 'Mixer')).toBeChecked()
  await expect(plugin(page, 'Matrix')).toBeChecked()
  expect((await page.evaluate(() => window.fakeCore.request('state.get', {}))).plugins.external.enabled).toBe(true)
})

test('沒有完成_說明並留在原頁，可以再試一次', async ({ page }) => {
  await button(page, '下一步').click()
  await source(page, 'System').fill('系統')
  await page.evaluate(() => (window.fakeCore.setupFails = true))
  await button(page, '先不建立').click()
  await expect(page.getByRole('alert')).toHaveText('沒有完成，請再試一次。')
  await expect(source(page, 'System')).toHaveValue('系統')
  await page.evaluate(() => (window.fakeCore.setupFails = false))
  await button(page, '先不建立').click()
  await expect(main(page)).toBeVisible()
})

test('第一次開啟時的訊息_照常累積但不跳出，也不能離開到設定', async ({ page, panel }) => {
  await page.evaluate(() => window.fakeCore.propose())
  await painted(page)
  await expect(page.locator('.toast')).toHaveCount(0)
  await expect(page.locator('footer').getByRole('button')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(page.getByRole('heading', { name: '要控制哪個軟體？' })).toBeVisible()
  const { messages } = await panel.core()
  expect(Object.values(messages).map(({ read }) => read)).toEqual([false])
})

for (const [width, height] of [[620, 428], [400, 428]] as const) {
  for (const language of ['zh-TW', 'zh-CN', 'ja', 'en'] as const) {
    test(`${width}×${height} ${language}_兩頁都沒有橫向捲動，按鈕都看得到`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await page.evaluate((to) => window.panel.updateSettings({ language: to }), language)
      await page.locator('[data-plugin=windows]').click()
      for (const name of ['plugins', 'faders']) {
        const setup = page.locator(`[data-setup=${name}]`)
        await expect(setup).toBeVisible()
        await painted(page)
        const problems = await setup.evaluate((root) => {
          const area = root.getBoundingClientRect()
          const scroll = root.querySelector('.scroll')!
          const cut = [...root.querySelectorAll<HTMLElement>('.actions button')].filter((one) => {
            const box = one.getBoundingClientRect()
            return box.left < area.left || box.right > area.right || box.bottom > area.bottom || one.scrollWidth > one.clientWidth
          })
          return [scroll.scrollWidth - scroll.clientWidth, cut.map((one) => one.textContent), scroll.clientHeight > 150]
        })
        expect(problems).toEqual([0, [], true])
        if (name === 'plugins') await setup.locator('.primary').click()
      }
    })
  }
}

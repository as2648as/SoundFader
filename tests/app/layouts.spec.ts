/** 正式版從插件資料夾載入排法。預覽頁不經過主程式，也沒有相同的內容安全政策，所以要另外測。 */
import { expect, test, type Page } from '@playwright/test'
import { availableParallelism } from 'node:os'
import { Worker } from 'node:worker_threads'
import { plainView } from '../fixtures/plain-view.ts'
import { enable, expectWithheld, openPlugin, World } from './app.ts'

let world: World
test.afterEach(() => world.close())

/** 排法面板裡，每一種排法的按鈕。 */
async function openLayouts(page: Page) {
  await page.getByRole('button', { name: '排法與推桿樣式' }).click()
  return page.getByRole('group', { name: '排法與推桿樣式' }).locator('.layouts > button')
}

/** 用名稱選，等它出現在面板裡：剛啟用的插件還在載入時，面板裡只有內建的。 */
async function chooseLayout(page: Page, name: string) {
  await (await openLayouts(page)).filter({ hasText: name }).click()
}

/** 每個群組各佔一列，靠右 7px；`before` 在檔案開頭執行，`during` 在排列時執行。 */
const stack = ({ before = '', during = '' } = {}) => `${before}
export default [{
  api: 1, id: 'stack', name: { en: 'Stack' }, icon: 'M1 1h32v20H1z',
  arrange({ area, gap, groups }) {
    ${during}
    let y = 0
    const boxes = {}
    for (const { id, forms: { rows } } of groups) {
      boxes[id] = { x: 7, y, width: area.width - 7, height: rows.natural.height, form: 'rows' }
      y += rows.natural.height + gap
    }
    return { height: y, boxes }
  },
}]`

/** 裝置連上之前推桿是停用的，操作沒有作用。 */
const operable = (page: Page) => expect(page.getByRole('slider').first()).toHaveAttribute('aria-disabled', 'false')

const lefts = (page: Page) => page.locator('.card').evaluateAll((cards) => [...new Set(cards.map((one) => (one as HTMLElement).offsetLeft))])

test('內建排法_從插件資料夾載入並沿用舊版的每列幾組，沒有被內容安全政策擋下', async () => {
  world = new World('builtin')
  const app = await world.open()
  await app.reload()
  await app.page.locator('.card').first().waitFor()
  const layouts = await openLayouts(app.page)
  await expect(layouts).toHaveText(['清單', '分頁', '依序排列', '自由擺放', '正在播放'])
  await expect(layouts.nth(2)).toHaveAttribute('aria-pressed', 'true')
  await expect(app.page.getByRole('group', { name: '每列幾個' }).getByRole('button', { name: '2' })).toHaveAttribute('aria-pressed', 'true')
  expect(app.errors).toEqual([])
})

test('外部排法_同意後載入並用來排列，重新開啟後直接使用', async () => {
  world = new World('external')
  world.addPlugin('com.example.studio', 'Studio', 'layouts', stack())
  const app = await world.open()
  await app.reload()
  await enable(app.page, 'Studio')
  await app.page.keyboard.press('Escape')
  const layouts = await openLayouts(app.page)
  await expect(layouts).toHaveText(['清單', '分頁', '依序排列', '自由擺放', '正在播放', 'Stack'])
  await layouts.last().click()
  await expect.poll(() => lefts(app.page)).toEqual([7])
  expect(app.errors).toEqual([])
  await world.saved('settings.json', 'com.example.studio/stack')
  await app.quit()

  const again = await world.open()
  await expect.poll(() => lefts(again.page)).toEqual([7])
  // 停用後主程式就不再提供檔案
  const file = await again.page.evaluate(async () => {
    const loaded = performance.getEntriesByType('resource').map(({ name }) => name)
    return loaded.find((name) => name.includes('com.example.studio'))!
  })
  const status = (url: string) => again.page.evaluate((to) => import(to).then(() => 'ok', () => 'refused'), `${url}?${Math.random()}`)
  expect(file).toContain('plugin.localhost/com.example.studio/layouts/')
  expect(await status(file)).toBe('ok')
  await openPlugin(again.page, 'Studio')
  await again.page.getByLabel('啟用').click()
  await expect(again.page.getByLabel('啟用')).not.toBeChecked()
  expect(await status(file)).toBe('refused')
})

test('清單_重新開啟後保留選擇、清單位置與同時顯示的輸出', async () => {
  world = new World('list')
  const app = await world.open()
  await app.reload()
  await app.page.locator('.card').first().waitFor()
  await chooseLayout(app.page, '清單')
  await app.page.getByRole('group', { name: '清單放在' }).getByRole('button', { name: '右側' }).click()
  await app.page.keyboard.press('Escape')
  const cards = (page: Page) => page.locator('.card').evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.group))
  const isOnRight = (page: Page) =>
    page.evaluate(() => document.querySelector('.list')!.getBoundingClientRect().left > document.querySelector('main')!.getBoundingClientRect().left)
  await app.page.locator('.list [data-output]').nth(1).getByRole('button', { name: /^同時顯示/ }).click()
  await expect(app.page.locator('.card')).toHaveCount(2)
  const before = await cards(app.page)
  expect(await isOnRight(app.page)).toBe(true)
  expect(app.errors).toEqual([])
  await world.saved('settings.json', '"side": "right"')
  await world.saved('layout.json', '"open"')
  await app.quit()

  const again = await world.open()
  await expect(again.page.locator('.card')).toHaveCount(2)
  expect(await cards(again.page)).toEqual(before)
  expect(await isOnRight(again.page)).toBe(true)
})

test('自由擺放_拖曳與縮放可以逐步復原，重新開啟後位置與大小相同', async () => {
  world = new World('grid')
  const app = await world.open()
  await app.reload()
  await app.page.locator('.card').first().waitFor()
  const boxes = (page: Page) =>
    page.locator('.card').evaluateAll((cards) =>
      cards.map((one) => {
        const { offsetLeft, offsetTop, offsetWidth, offsetHeight } = one as HTMLElement
        return [(one as HTMLElement).dataset.group, offsetLeft, offsetTop, offsetWidth, offsetHeight].join(' ')
      }),
    )
  await chooseLayout(app.page, '自由擺放')
  await app.page.keyboard.press('Escape')
  await app.page.getByRole('button', { name: '編輯版面', exact: true }).click()
  await app.page.locator('[data-guides]').waitFor()
  const start = await boxes(app.page)
  const grip = app.page.locator('[data-group-grip]').first()
  const { x, y } = (await grip.boundingBox())!
  await app.page.mouse.move(x + 5, y + 5)
  await app.page.mouse.down()
  await app.page.mouse.move(x + 200, y + 105, { steps: 6 })
  await app.page.mouse.up()
  await expect.poll(() => boxes(app.page)).not.toEqual(start)
  const moved = await boxes(app.page)
  await grip.press('Shift+ArrowRight')
  await expect.poll(() => boxes(app.page)).not.toEqual(moved)
  // 縮放與拖曳各一步；全部復原後再拖一次，存下來的才不是原本的
  await app.page.keyboard.press('Control+z')
  await expect.poll(() => boxes(app.page)).toEqual(moved)
  await app.page.locator('[data-undo]').click()
  await expect.poll(() => boxes(app.page)).toEqual(start)
  await expect(app.page.locator('[data-undo]')).toBeDisabled()
  await grip.press('Shift+ArrowRight')
  await expect.poll(() => boxes(app.page)).not.toEqual(start)
  await app.page.getByRole('button', { name: '完成' }).click()
  const before = await boxes(app.page)
  await world.saved('layout.json', 'soundfader.layouts/grid')
  await app.quit()

  const again = await world.open()
  await expect.poll(() => boxes(again.page)).toEqual(before)
  expect(app.errors).toEqual([])
})

test('清單與自己畫的外部排法_從插件資料夾載入並可以操作，沒有被內容安全政策擋下', async () => {
  world = new World('view')
  world.addPlugin('com.example.view', 'View', 'layouts', `export default [${plainView()}]`)
  const app = await world.open()
  await app.reload()
  await app.page.locator('.card').first().waitFor()
  const stage = (page: Page) => page.locator('[data-stage]')
  await app.page.getByRole('button', { name: '清單', exact: true }).click()
  await expect(stage(app.page)).toHaveAttribute('data-stage', 'soundfader.layouts/list')
  await app.page.locator('[data-tour=outputs]').waitFor()
  await app.page.locator('[data-channel] .body > *').first().waitFor()
  // 樣式表沒有被擋下
  await expect(app.page.locator('main .frame')).toHaveCSS('border-top-left-radius', '9px')

  await enable(app.page, 'View')
  await app.page.keyboard.press('Escape')
  await chooseLayout(app.page, 'Plain')
  await app.page.keyboard.press('Escape')
  await expect(stage(app.page)).toHaveAttribute('data-stage', 'com.example.view/plain')
  const row = app.page.locator('.plain [data-channel]').first()
  await row.locator('[data-bar]').click({ position: { x: 40, y: 10 } })
  const level = row.getByRole('textbox')
  const lowered = await level.inputValue()
  expect(Number(lowered)).toBeLessThan(-20)
  expect(app.errors).toEqual([])
  await world.saved('settings.json', 'com.example.view/plain')
  await app.quit()

  const again = await world.open()
  await expect(stage(again.page)).toHaveAttribute('data-stage', 'com.example.view/plain')
  await expect(again.page.locator('.plain [data-channel]').first().getByRole('textbox')).toHaveValue(lowered)
})

/** 選好的排法存檔之後才停住，重新開啟時設定仍然是它。 */
const LATER = 'setTimeout(() => { for (;;); }, 1500);'

for (const [when, layout, script] of [
  ['放上之後', 'plain', `export default [${plainView({ before: LATER })}]`],
  ['排列之後', 'stack', stack({ during: LATER })],
  ['載入時', null, stack({ before: 'for (;;);' })],
] as const) {
  test(`外部排法在${when}無窮迴圈_仍能結束程式，重新開啟後說明並可以調音量與換排法`, async () => {
    world = new World(`loop-${layout ?? 'import'}`)
    world.addPlugin('com.example.loop', 'Loop', 'layouts', script)
    const app = await world.open()
    await app.page.locator('.card').first().waitFor()
    // 畫面會停住，所以不等這些操作完成
    void enable(app.page, 'Loop')
      .then(() => app.page.keyboard.press('Escape'))
      .then(() => layout && chooseLayout(app.page, layout === 'stack' ? 'Stack' : 'Plain'))
      .catch(() => {})
    await world.saved('settings.json', layout ? `com.example.loop/${layout}` : 'com.example.loop')
    // 選好之後過一段時間才停住
    await new Promise((resolve) => setTimeout(resolve, 3000))
    await app.closeWindow()

    const again = await world.open()
    await expectWithheld(again.page, 'Loop')
    await again.page.locator('.card').first().waitFor()
    await expect(again.page.locator('[data-stage]')).toHaveCount(0)
    expect(await lefts(again.page)).not.toEqual([7])
    await operable(again.page)
    // 只有總輸出的群組很窄，不顯示數值
    const fader = again.page.getByRole('slider').first()
    const before = (await fader.getAttribute('aria-valuenow'))!
    await fader.press('ArrowDown')
    await expect(fader).not.toHaveAttribute('aria-valuenow', before)
    await chooseLayout(again.page, '依序排列')
    await expect(again.page.locator('.card').first()).toBeVisible()
    await openPlugin(again.page, 'Loop')
    const pane = again.page.getByRole('tabpanel')
    await expect(pane).toContainText('畫面沒有回應')
    await expect(pane.getByRole('button', { name: '重新啟動' })).toBeVisible()
    await again.page.getByLabel('啟用').click()
    await expect(again.page.getByLabel('啟用')).not.toBeChecked()
    await expect(again.page.getByText('先不載入外部的排法、樣式與小工具')).toHaveCount(0)
  })
}

test('畫面停住時電腦也很忙_關閉後重新開啟仍先不載入', async () => {
  world = new World('loop-busy')
  world.addPlugin('com.example.loop', 'Loop', 'layouts', `${LATER} ${stack()}`)
  const app = await world.open()
  await app.page.locator('.card').first().waitFor()
  void enable(app.page, 'Loop').catch(() => {})
  await world.saved('settings.json', 'com.example.loop')
  await new Promise((resolve) => setTimeout(resolve, 3000))
  // 看不到的畫面優先權最低，處理器全部忙碌時分不到時間
  const busy = Array.from({ length: availableParallelism() }, () => new Worker('for (;;);', { eval: true }))
  await app.closeWindow().finally(() => Promise.all(busy.map((worker) => worker.terminate())))

  const again = await world.open()
  await expectWithheld(again.page, 'Loop')
})

test('畫面當掉_第一次照常使用外部排法，再當掉就先不載入並說明，可以再試一次', async () => {
  world = new World('crash')
  world.addPlugin('com.example.studio', 'Studio', 'layouts', stack())
  const app = await world.open()
  await enable(app.page, 'Studio')
  await app.page.keyboard.press('Escape')
  await chooseLayout(app.page, 'Stack')
  await expect.poll(() => lefts(app.page)).toEqual([7])
  await world.saved('settings.json', 'com.example.studio/stack')

  await app.crash()
  await expect.poll(() => lefts(app.page)).toEqual([7])
  await operable(app.page)
  await app.crash()
  await expect(app.page.getByText('先不載入外部的排法、樣式與小工具')).toBeVisible()
  await app.page.locator('.card').first().waitFor()
  expect(await lefts(app.page)).not.toEqual([7])
  await operable(app.page)
  await app.page.getByRole('button', { name: '全部再試一次' }).click()
  await expect.poll(() => lefts(app.page)).toEqual([7])
  await app.quit()
})

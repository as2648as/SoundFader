/** 正式版從插件資料夾載入排法。預覽頁不經過主程式，也沒有相同的內容安全政策，所以要另外測。 */
import { expect, test, type Page } from '@playwright/test'
import { plainView } from '../fixtures/plain-view.ts'
import { enable, openPlugin, World } from './app.ts'

let world: World
test.afterEach(() => world.close())

/** 工具列的「總覽排法」裡，每一種排法的按鈕。 */
async function openLayouts(page: Page) {
  await page.getByRole('button', { name: '總覽排法' }).click()
  return page.getByRole('group', { name: '總覽排法' }).locator('.layouts button')
}

/** 用名稱選，等它出現在清單裡：剛啟用的插件還在載入時，清單裡只有內建的。 */
async function chooseLayout(page: Page, name: string) {
  await (await openLayouts(page)).filter({ hasText: name }).click()
}

/** 每個群組各佔一列，靠右 7px；`before` 在檔案開頭執行，`during` 在排列時執行。 */
const stack = ({ before = '', during = '' } = {}) => `${before}
export default [{
  api: 1, id: 'fill', name: { en: 'Stack' }, icon: 'M1 1h32v20H1z', usesFaderHeight: false,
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
  await expect(layouts).toHaveText(['靠左貼齊', '填滿空間', '收合側欄', '固定側欄', '自由網格'])
  await expect(layouts.first()).toHaveAttribute('aria-pressed', 'true')
  await expect(app.page.getByRole('group', { name: '每列幾組' }).getByRole('button', { name: '2' })).toHaveAttribute('aria-pressed', 'true')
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
  await expect(layouts).toHaveText(['靠左貼齊', '填滿空間', '收合側欄', '固定側欄', '自由網格', 'Stack'])
  await layouts.last().click()
  await expect.poll(() => lefts(app.page)).toEqual([7])
  expect(app.errors).toEqual([])
  await world.saved('settings.json', 'com.example.studio/fill')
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

test('固定側欄_重新開啟後保留選擇、側欄位置與折疊，說明照樣顯示', async () => {
  world = new World('rail')
  const app = await world.open()
  await app.reload()
  await app.page.locator('.card').first().waitFor()
  await chooseLayout(app.page, '固定側欄')
  await app.page.getByRole('group', { name: '側欄位置' }).getByRole('button', { name: '右側' }).click()
  await app.page.keyboard.press('Escape')
  for (const title of await app.page.locator('.card h3').all()) await title.click()
  const note = (page: Page) => page.getByText('點右側的群組，展開到這裡')
  await expect(note(app.page)).toBeVisible()
  const before = await lefts(app.page)
  expect(before).toHaveLength(1)
  expect(app.errors).toEqual([])
  await world.saved('settings.json', 'soundfader.layouts/rail')
  await world.saved('layout.json', '"folded": true')
  await app.quit()

  const again = await world.open()
  await expect(note(again.page)).toBeVisible()
  expect(await lefts(again.page)).toEqual(before)
})

test('自由網格_拖曳與縮放可以逐步復原，重新開啟後位置與大小相同', async () => {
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
  await chooseLayout(app.page, '自由網格')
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

test('單一輸出與自己畫的外部排法_從插件資料夾載入並可以操作，沒有被內容安全政策擋下', async () => {
  world = new World('view')
  world.addPlugin('com.example.view', 'View', 'layouts', `export default [${plainView()}]`)
  const app = await world.open()
  await app.reload()
  await app.page.locator('.card').first().waitFor()
  const stage = (page: Page) => page.locator('[data-stage]')
  await app.page.getByRole('button', { name: '單一輸出' }).click()
  await expect(stage(app.page)).toHaveAttribute('data-stage', 'soundfader.layouts/single')
  await app.page.locator('[data-tour=outputs]').waitFor()
  await app.page.locator('[data-channel] .body > *').first().waitFor()
  // 樣式表沒有被擋下
  await expect(app.page.locator('main .frame')).toHaveCSS('border-top-left-radius', '9px')

  await enable(app.page, 'View')
  await app.page.keyboard.press('Escape')
  await app.page.getByRole('button', { name: '總覽', exact: true }).click()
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

test('自己畫的外部排法放上時無窮迴圈_重新開啟後仍能調音量與換排法', async () => {
  world = new World('loop-mount')
  world.addPlugin('com.example.loop', 'Loop', 'layouts', `export default [${plainView({ before: 'for (;;);' })}]`)
  const app = await world.open()
  await app.page.locator('.card').first().waitFor()
  // 畫面會停住，所以不等這些操作完成
  void enable(app.page, 'Loop')
    .then(() => app.page.keyboard.press('Escape'))
    .then(() => chooseLayout(app.page, 'Plain'))
    .catch(() => {})
  await world.saved('settings.json', 'com.example.loop/plain')
  await world.saved('session.json', 'com.example.loop')
  await app.kill()

  const again = await world.open()
  await again.page.locator('.card').first().waitFor()
  await expect(again.page.locator('[data-stage]')).toHaveCount(0)
  const level = again.page.locator('[data-channel]').first().getByRole('textbox')
  await operable(again.page)
  const before = await level.inputValue()
  await again.page.getByRole('slider').first().press('ArrowDown')
  await expect(level).not.toHaveValue(before)
  await (await openLayouts(again.page)).first().click()
  await expect(again.page.locator('.card').first()).toBeVisible()
  await openPlugin(again.page, 'Loop')
  await expect(again.page.getByRole('tabpanel')).toContainText('沒有再回應')
})

for (const [when, script] of [
  ['排列時', stack({ during: 'for (;;);' })],
  ['載入時', stack({ before: 'for (;;);' })],
] as const) {
  test(`外部排法在${when}無窮迴圈_重新開啟後主視窗與設定可以使用`, async () => {
    world = new World(when === '排列時' ? 'loop-arrange' : 'loop-import')
    world.addPlugin('com.example.loop', 'Loop', 'layouts', script)
    const app = await world.open()
    await app.page.locator('.card').first().waitFor()
    // 畫面會停住，所以不等這些操作完成
    void enable(app.page, 'Loop')
      .then(() => app.page.keyboard.press('Escape'))
      .then(() => chooseLayout(app.page, 'Stack'))
      .catch(() => {})
    await world.saved('settings.json', when === '排列時' ? 'com.example.loop/fill' : 'com.example.loop')
    await world.saved('session.json', 'com.example.loop')
    await app.kill()

    const again = await world.open()
    await again.page.locator('.card').first().waitFor()
    expect(await lefts(again.page)).not.toEqual([7])
    await openPlugin(again.page, 'Loop')
    const pane = again.page.getByRole('tabpanel')
    await expect(pane).toContainText('沒有再回應')
    await expect(pane.getByRole('button', { name: '重新啟動' })).toBeVisible()
    await again.page.getByLabel('啟用').click()
    await expect(again.page.getByLabel('啟用')).not.toBeChecked()
    await again.page.keyboard.press('Escape')
    await expect(again.page.locator('.card').first()).toBeVisible()
  })
}

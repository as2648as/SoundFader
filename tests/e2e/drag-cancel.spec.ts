/** 取消拖曳後才放開滑鼠，不能當成點擊。放開時滑鼠仍在原本的東西上，所以每次都會有點擊。 */
import type { Page } from '@playwright/test'
import { arranged, card, expect, overview, test, type PanelPage } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const output = (page: Page) => page.locator('.list [data-output=phone] .name')

const DRAGS: [name: string, target: (page: Page) => ReturnType<Page['locator']>, clicked: (panel: PanelPage) => Promise<boolean>][] = [
  ['群組標題', (page) => card(page, 'phone').getByRole('heading'), async (panel) => (await panel.core()).groups.phone.folded],
  ['輸出', output, async ({ page }) => (await output(page).getAttribute('aria-pressed')) === 'true'],
  ['按鈕', (page) => page.locator('[data-pad=micall]'), async (panel) => (await panel.inspector().count()) > 0],
]

/** 拖曳後按 Esc，原本的東西已經回到滑鼠下，但還沒放開。 */
async function cancelDrag(panel: PanelPage, name: string, target: (typeof DRAGS)[number][1]) {
  const { page } = panel
  if (name === '群組標題') await overview(page, 'horizontal')
  await panel.startEditing()
  await arranged(page)
  const box = (await target(page).boundingBox())!
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + 12, y + 8, { steps: 4 })
  await page.keyboard.press('Escape')
  // 動畫播完，原本的東西回到滑鼠下
  await arranged(page)
  await page.mouse.move(x, y)
  return { x, y }
}

for (const [name, target, clicked] of DRAGS) {
  test(`拖曳${name}時按 Esc 再放開_不當成點擊，下一次點擊照常`, async ({ panel, page }) => {
    const { x, y } = await cancelDrag(panel, name, target)
    await page.mouse.up()
    expect(await clicked(panel)).toBe(false)
    await expect(page.getByRole('button', { name: '完成' })).toBeVisible()
    await page.mouse.click(x, y)
    await expect.poll(() => clicked(panel)).toBe(true)
  })

  // 電腦忙碌時，下一次點擊會比計時器先處理；停住時鐘就每次都是這個順序
  test(`拖曳${name}時按 Esc 再放開_計時器還沒執行就再點一次，仍然有作用`, async ({ panel, page }) => {
    const { x, y } = await cancelDrag(panel, name, target)
    await page.clock.install()
    await page.clock.pauseAt(Date.now() + 1000)
    await page.mouse.up()
    expect(await clicked(panel)).toBe(false)
    await page.mouse.click(x, y)
    await expect.poll(() => clicked(panel)).toBe(true)
  })
}

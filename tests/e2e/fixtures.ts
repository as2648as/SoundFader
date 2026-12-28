import { expect, test as base, type Locator, type Page } from '@playwright/test'
import { openPanel } from './setup.ts'

export class PanelPage {
  readonly page: Page

  constructor(page: Page) {
    this.page = page
  }

  channel = (id: string): Locator => this.page.locator(`[data-channel=${id}]`)
  slider = (id: string) => this.channel(id).getByRole('slider')
  level = (id: string) => this.channel(id).getByRole('textbox')
  pad = (id: string) => this.page.locator(`[data-pad=${id}]`)

  /** 編輯側欄。 */
  readonly inspector = () => this.page.getByRole('complementary')

  startEditing = () => this.page.getByRole('button', { name: '編輯版面', exact: true }).click()

  /** 編輯版面時點名稱，在側欄打開它。 */
  editChannel = (id: string) => this.channel(id).locator('.title').last().click()

  core = () => this.page.evaluate(() => window.fakeCore.request('state.get', {}))

  /** 核心目前的音量，用來確認操作有送出，不只是畫面改變。 */
  coreLevel = (id: string) =>
    this.page.evaluate(async (fader) => (await window.fakeCore.request('state.get', {})).faders[fader].db, id)

  /** 按住推桿中央，回傳用來移動的函式。 */
  async grab(id: string) {
    const box = (await this.slider(id).boundingBox())!
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
    await this.page.mouse.move(x, y)
    await this.page.mouse.down()
    return (dx: number, dy: number) => this.page.mouse.move(x + dx, y + dy, { steps: 4 })
  }
}

/** 總覽換一種排法；數字是靠左貼齊每列幾組。 */
export const chooseLayout = (page: Page, choice: 'fill' | 'pack' | 'side' | 1 | 2 | 3 | 4) =>
  page.evaluate(
    (to) =>
      window.panel.updateSettings({
        layout: `soundfader.layouts/${typeof to === 'number' ? 'pack' : to}`,
        layoutOptions: { 'soundfader.layouts/pack': { columns: typeof to === 'number' ? String(to) : 'auto' } },
      }),
    choice,
  )

/** 改變大小、方向或折疊後，下一次繪製才會排好，量位置前要先等；動畫直接跳到最後。 */
export const arranged = (page: Page) =>
  page.evaluate(async () => {
    for (let frame = 0; frame < 2; frame++) await new Promise((done) => requestAnimationFrame(done))
    for (const animation of document.querySelector('.view')!.getAnimations({ subtree: true })) {
      if (animation.effect!.getComputedTiming().endTime !== Infinity) animation.finish()
    }
    await new Promise((done) => requestAnimationFrame(done))
  })

/** 總覽的一個群組。 */
export const card = (page: Page, id: string) => page.locator(`[data-group=${id}]`)

/** 打開總覽並選方向。 */
export const overview = (page: Page, direction: 'vertical' | 'horizontal') =>
  page.evaluate((to) => window.panel.updateSettings({ view: 'overview', directions: { overview: to } }), direction)

/** 記下之後送到核心的操作。 */
export const recordRequests = (page: Page) =>
  page.evaluateHandle(() => {
    const sent: { method: string; params: unknown }[] = []
    const { fakeCore } = window
    const request = fakeCore.request.bind(fakeCore)
    fakeCore.request = (method, params) => {
      sent.push({ method, params: structuredClone(params) })
      return request(method, params)
    }
    return sent
  })

/** 找出重疊、超出，或內容被切掉的群組。 */
export async function findProblems(page: Page): Promise<string[]> {
  await arranged(page)
  return page.evaluate(() => {
    const view = document.querySelector('.view')!
    const area = view.getBoundingClientRect()
    const problems = view.scrollWidth > view.clientWidth + 1 ? ['出現橫向捲軸'] : []
    const cards = [...view.querySelectorAll<HTMLElement>('.card')].map((element) => ({
      element,
      id: element.dataset.group!,
      box: element.getBoundingClientRect(),
    }))
    for (const [index, { element, id, box }] of cards.entries()) {
      if (box.left < area.left - 1 || box.right > area.left + view.clientWidth + 1) problems.push(`${id} 超出區域`)
      if (element.scrollHeight > element.clientHeight + 1) problems.push(`${id} 少了 ${element.scrollHeight - element.clientHeight}px`)
      for (const other of cards.slice(index + 1)) {
        const [a, b] = [box, other.box]
        if (a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1) {
          problems.push(`${id} 和 ${other.id} 重疊`)
        }
      }
    }
    return problems
  })
}

/** 每個測試都從同樣的面板開始，並確認過程中沒有任何錯誤，包含被內容安全政策擋下的樣式。 */
export const test = base.extend<{ panel: PanelPage }>({
  panel: [async ({ page }, use) => {
    const errors: string[] = []
    page.on('pageerror', (error) => errors.push(error.message))
    page.on('console', (message) => message.type() === 'error' && errors.push(message.text()))
    await openPanel(page)
    await use(new PanelPage(page))
    expect(errors).toEqual([])
  }, { auto: true }],
})

export { expect }

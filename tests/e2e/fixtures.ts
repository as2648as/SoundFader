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

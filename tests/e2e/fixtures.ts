import { expect, test as base, type Locator, type Page } from '@playwright/test'
import { openPanel } from './setup.ts'

export class PanelPage {
  readonly page: Page

  constructor(page: Page) {
    this.page = page
  }

  channel = (id: string): Locator => this.page.locator(`[data-channel="${id}"]`)
  /** 樣式畫的外框。 */
  frame = (id: string) => this.channel(id).locator('.body > *')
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

/** 改變視窗大小或狀態後，下一次繪製才會重新量測，所以量版面前要先等。 */
export const painted = (page: Page) =>
  page.evaluate(() => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done()))))

/** 排法面板。 */
export const layoutsPopup = (page: Page) => page.getByRole('group', { name: '排法與推桿樣式' })

export async function openLayouts(page: Page) {
  await page.getByRole('button', { name: '排法與推桿樣式' }).click()
  return layoutsPopup(page)
}

/** 清單裡一個輸出的名稱，按下只看它；主畫面顯示時 `aria-pressed` 是 true。 */
export const outputButton = (page: Page, name: string) => page.locator('.list').getByRole('button', { name, exact: true })

/** 換成依序排列或自由擺放；數字是依序排列每列幾個。 */
export const chooseLayout = (page: Page, choice: 'flow' | 'grid' | 1 | 2 | 3 | 4) =>
  page.evaluate(
    (to) =>
      window.panel.updateSettings({
        layout: `soundfader.layouts/${typeof to === 'number' ? 'flow' : to}`,
        layoutOptions: { 'soundfader.layouts/flow': { columns: typeof to === 'number' ? String(to) : 'auto' } },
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

/** 編輯版面時標題上的圓點，用來拖曳或按方向鍵。 */
export const grip = (page: Page, id: string) => card(page, id).locator('[data-group-grip]')

/** 預覽一開始的四個群組在內容區的位置與大小。 */
export async function places(page: Page) {
  await arranged(page)
  const all = await Promise.all(
    GROUPS.map((id) => card(page, id).evaluate((one: HTMLElement) => ({ x: one.offsetLeft, y: one.offsetTop, width: one.offsetWidth, height: one.offsetHeight }))),
  )
  return Object.fromEntries(GROUPS.map((id, index) => [id, all[index]]))
}
const GROUPS = ['dac', 'win', 'vmic', 'phone']

/** 按住一個位置移動；不放開。 */
export async function drag(page: Page, target: Locator, dx: number, dy: number) {
  const box = (await target.boundingBox())!
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + dx / 2, y + dy / 2, { steps: 3 })
  await page.mouse.move(x + dx, y + dy, { steps: 3 })
  await arranged(page)
}

/** 打開總覽並選方向。 */
export const overview = (page: Page, direction: 'vertical' | 'horizontal') =>
  page.evaluate((to) => window.useView('overview', to), direction)

/** 按著不放，系統會自動重複；不放開。 */
export async function holdKey(page: Page, key: string) {
  for (let count = 0; count < 4; count++) await page.keyboard.down(key)
}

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

/** 送到核心的群組操作，例如折疊與排列。 */
export const saves = async (sent: Awaited<ReturnType<typeof recordRequests>>) =>
  (await sent.jsonValue()).filter(({ method }) => method.startsWith('group.')).map(({ method }) => method)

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

/** 狀態列高度改變、放不下、重疊，或看不到一定要有的按鈕。 */
export async function statusBarProblems(page: Page) {
  await painted(page)
  return page.locator('footer').evaluate((footer) => {
    const found: string[] = []
    const outer = footer.getBoundingClientRect()
    if (outer.height !== 30) found.push(`高度是 ${outer.height}`)
    if (footer.scrollWidth > footer.clientWidth) found.push(`多出 ${footer.scrollWidth - footer.clientWidth}px`)
    const shown = [...footer.querySelectorAll('button, select, input, .lamp, [data-widget]')]
      .filter((one) => !one.parentElement!.closest('[data-widget]'))
      .map((one) => ({ name: one.getAttribute('aria-label') ?? one.textContent!.trim(), box: one.getBoundingClientRect() }))
      .filter(({ box }) => box.width > 0)
    for (const [index, { name, box }] of shown.entries()) {
      if (box.left < outer.left || box.right > outer.right || box.top < outer.top || box.bottom > outer.bottom) found.push(`${name} 超出狀態列`)
      const next = shown[index + 1]
      if (next && next.box.left < box.right - 0.5) found.push(`${name} 和 ${next.name} 重疊`)
    }
    for (const button of ['[data-tour=edit], [data-done]', '[data-tour=settings]', '[data-opens=messages]']) {
      if (!footer.querySelector<HTMLElement>(button)?.offsetWidth) found.push(`看不到 ${button}`)
    }
    const current = footer.querySelectorAll('[data-layout][aria-pressed=true]')
    if (current.length !== 1 || (current[0] as HTMLElement).offsetWidth === 0) found.push('看不到目前的排法')
    return found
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

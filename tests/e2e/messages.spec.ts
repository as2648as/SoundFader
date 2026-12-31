/** 訊息的排版。測試用的瀏覽器平常不畫捲軸，這裡要畫出來，才知道有沒有擠到內容。 */
import { edge } from './browser.ts'
import { expect, test } from './fixtures.ts'

test.use({ launchOptions: { ...edge(), ignoreDefaultArgs: ['--hide-scrollbars'] } })

test('訊息的文字都從標題對齊_長的項目換行後不疊在一起，出現捲軸時內容不移動', async ({ page }) => {
  const post = (kind: string) =>
    page.evaluate((to) => {
      const names = ['Voicemeeter Virtual Input → Topping USB Audio Device', 'Microphone (Yamaha Steinberg USB) → XV272U (NVIDIA High Definition Audio)', 'System → Phone']
      const items = names.map((title) => ({ title, body: [], target: { type: 'fader' as const, id: 'f1' } }))
      window.fakeCore.addMessage({ kind: to, level: 'info', title: 'Found faders', body: 'They are hidden for now', items, buttons: [{ id: 'keep', label: 'Keep', primary: false }] })
    }, kind)
  await post('first')
  await page.getByRole('button', { name: '訊息 (1)' }).click()
  const card = page.getByRole('dialog', { name: '訊息' }).locator('article').last()
  /** 文字實際畫在哪裡。 */
  const measure = () =>
    card.evaluate((element) => {
      const text = (one: Element) => {
        const range = document.createRange()
        range.selectNodeContents(one)
        return range.getBoundingClientRect()
      }
      const all = (selector: string) => [...element.querySelectorAll(selector)].map(text)
      const lefts = [...all('header b'), ...all('.body'), element.querySelector('.buttons')!.getBoundingClientRect()].map(({ left }) => Math.round(left))
      return { lefts, items: all('li').map(({ top, bottom }) => ({ top, bottom })), right: text(element.querySelector('time')!).right }
    })
  const alone = await measure()
  expect(new Set(alone.lefts).size).toBe(1)
  alone.items.slice(1).forEach(({ top }, index) => expect(top).toBeGreaterThanOrEqual(alone.items[index].bottom))
  for (const kind of ['second', 'third', 'fourth', 'fifth']) await post(kind)
  const list = page.getByRole('dialog', { name: '訊息' }).locator('.list')
  await expect.poll(() => list.evaluate((element) => element.scrollHeight > element.clientHeight)).toBe(true)
  const scrolled = await measure()
  expect(scrolled.lefts).toEqual(alone.lefts)
  expect(scrolled.right).toBe(alone.right)
})

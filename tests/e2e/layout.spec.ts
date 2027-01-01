import type { Page } from '@playwright/test'
import { arranged, chooseLayout, expect, test } from './fixtures.ts'

const LANGUAGES = ['zh-TW', 'zh-CN', 'ja', 'en'] as const
const WIDTHS = [400, 560, 900, 1400]

/** 找出文字超出按鈕、超出視窗，或還沒代入參數的地方。 */
const findProblems = (page: Page) =>
  page.evaluate(() => {
    const problems: string[] = []
    const app = document.querySelector<HTMLElement>('.app')!
    if (/\{\w+\}|undefined|\[object/.test(app.innerText)) problems.push('有沒代入的文字')
    for (const pad of app.querySelectorAll<HTMLElement>('.pad')) {
      const text = pad.firstElementChild as HTMLElement
      if (text.scrollWidth > text.clientWidth + 1 || text.offsetHeight > pad.clientHeight) {
        problems.push(`按鈕放不下文字：${text.innerText}`)
      }
    }
    for (const element of app.querySelectorAll<HTMLElement>('footer, header, .menu button, .buttons button')) {
      if (element.scrollWidth > element.clientWidth + 1) problems.push(`超出範圍：${element.className} ${element.innerText}`)
    }
    for (const element of app.querySelectorAll<HTMLElement>('[data-popup]')) {
      const box = element.getBoundingClientRect()
      if (box.left < 0 || box.top < 0 || box.right > innerWidth || box.bottom > innerHeight) {
        problems.push(`超出視窗：${element.className}`)
      }
    }
    return problems
  })

for (const language of LANGUAGES) {
  test(`語言 ${language}_各種寬度與畫面都放得下`, async ({ panel, page }) => {
    await page.evaluate((to) => {
      window.panel.updateSettings({ language: to })
      window.fakeCore.setWindows(true)
      window.fakeCore.setLimited(true)
    }, language)
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 640 })
      for (const view of ['single', 'overview'] as const) {
        for (const direction of ['vertical', 'horizontal'] as const) {
          await page.evaluate(
            ([v, d]) => window.useView(v, d),
            [view, direction] as const,
          )
          await expect.poll(() => findProblems(page), `${width} ${view} ${direction}`).toEqual([])
        }
      }
      await page.evaluate(() => window.useView('single'))
      await panel.channel('dac').locator('[data-title-text]').locator('..').click()
      await expect.poll(() => findProblems(page), `${width} 右鍵選單`).toEqual([])
      await page.locator('[data-opens=messages]').click()
      await expect.poll(() => findProblems(page), `${width} 訊息`).toEqual([])
      await page.keyboard.press('Escape')
    }
  })
}

/** 找出編輯側欄裡被切掉，或讓側欄可以橫向捲動的地方。 */
const findPanelProblems = (page: Page) =>
  page.evaluate(() => {
    const panel = document.querySelector<HTMLElement>('aside')!
    const { left, right } = panel.getBoundingClientRect()
    const problems: string[] = []
    if (/\{\w+\}|undefined|\[object/.test(panel.innerText)) problems.push('有沒代入的文字')
    if (left < 0 || right > innerWidth) problems.push('側欄超出視窗')
    for (const element of panel.querySelectorAll<HTMLElement>('button, h2, h3, p, label, legend')) {
      const box = element.getBoundingClientRect()
      const cut = element.scrollWidth > element.clientWidth + 1 && element.clientWidth > 0
      if (cut || box.left < left || box.right > right) problems.push(`超出範圍：${element.tagName} ${element.innerText}`)
    }
    return problems
  })

for (const language of LANGUAGES) {
  test(`編輯版面 ${language}_各種寬度的側欄都放得下`, async ({ page }) => {
    await page.evaluate((to) => {
      window.panel.updateSettings({ language: to })
      window.fakeCore.setWindows(true)
      window.panel.editor.enter()
    }, language)
    const selections = [
      { kind: 'channel', id: 'f2' },
      { kind: 'channel', id: 'dac' },
      { kind: 'newFader' },
      { kind: 'pad', id: 'restart' },
      { kind: 'pad', id: 'listen' },
      { kind: 'newPad', x: 0, y: 1 },
    ] as const
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 900 })
      for (const selection of selections) {
        await page.evaluate((to) => window.panel.editor.select(to), selection)
        const where = `${width} ${JSON.stringify(selection)}`
        await expect.poll(() => findPanelProblems(page), where).toEqual([])
        await expect.poll(() => findProblems(page), where).toEqual([])
      }
      for (const tab of ['look', 'function'] as const) {
        await page.evaluate((to) => {
          window.panel.editor.select({ kind: 'pad', id: 'micall' })
          window.panel.editor.padTab = to
        }, tab)
        await expect.poll(() => findPanelProblems(page), `${width} ${tab}`).toEqual([])
      }
    }
  })
}

test('總覽的群組標題_有沒有標籤都一樣高，內容在同一行且不重疊', async ({ page }) => {
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.useView('overview')
    for (const id of ['ws', 'ws2', 'ws3']) window.panel.chooseMenuItem(id, `option\nwindows/spatial-${id}\ndolby`)
    window.panel.chooseMenuItem('ws', 'option\nwindows/communications\nws')
  })
  for (const layout of ['flow', 'grid', 1, 2, 3, 4] as const) {
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 640 })
      await chooseLayout(page, layout)
      await arranged(page)
      const problems = await page.evaluate(() =>
        [...document.querySelectorAll('.group-title')].flatMap((title) => {
          const box = title.getBoundingClientRect()
          // 兩個標籤加一個按鈕的圖示就要 80px，每列 4 組又是最小的視窗時放不下
          if (box.width < 80) return []
          let left = box.left - 1
          return [...title.querySelectorAll('h3, .badge, button')].flatMap((element) => {
            const item = element.getBoundingClientRect()
            // 很窄時虛擬音效只能從右鍵選單改
            if (item.width === 0) return []
            const fits = item.left >= left - 1 && item.right <= box.right + 1
            left = item.right
            const inside = item.top >= box.top - 1 && item.bottom <= box.bottom + 1
            return box.height === 24 && fits && inside ? [] : [`${title.textContent} ${box.width}`]
          })
        }),
      )
      expect(problems, `${width} ${layout}`).toEqual([])
    }
  }
})

test('群組變窄_依序收起推桿數量、文字、選項、標籤，最後才縮短名稱，提示保留完整名稱', async ({ page }) => {
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.useView('overview')
    window.panel.chooseMenuItem('ws', 'option\nwindows/spatial-ws\ndolby')
    window.panel.setSolo('w1', true)
  })
  const card = page.locator('[data-group=ws]')
  const badge = card.getByRole('img', { name: '目前是Windows 預設輸出', includeHidden: true })
  const spatial = card.getByRole('button', { name: '虛擬音效：Dolby Atmos for Headphones', includeHidden: true })
  /** 由先收到後收；寬度直接指定，才不受排法影響。 */
  const shownAt = async (width: number) => {
    await card.evaluate((one, to) => (one.style.width = `${to}px`), width)
    await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))
    const parts = [card.locator('.arrow > span'), spatial.locator('em'), badge.locator('em'), spatial, badge]
    const shown = await Promise.all(parts.map((part) => part.isVisible()))
    const cut = await card.locator('h3').evaluate((name) => name.scrollWidth > name.clientWidth + 1)
    return { shown, cut }
  }
  for (const folded of [false, true]) {
    await page.evaluate((on) => window.panel.setFolded(['ws'], on), folded)
    await arranged(page)
    const seen = new Set<number>()
    for (let width = 420; width >= 60; width -= 5) {
      const { shown, cut } = await shownAt(width)
      const wanted = folded ? shown : shown.slice(1)
      const hidden = wanted.indexOf(true) < 0 ? wanted.length : wanted.indexOf(true)
      // 後面的還沒收完時，前面的一定都收起來了
      expect(wanted.slice(hidden).every(Boolean), `${width} ${wanted}`).toBe(true)
      if (cut) expect(hidden, `${width} 名稱被縮短`).toBe(wanted.length)
      seen.add(hidden)
    }
    // 每一段都會出現；有獨奏的標示時也一樣
    expect([...seen].sort()).toEqual(folded ? [0, 1, 2, 3, 4, 5] : [0, 1, 2, 3, 4])
    // 放寬後全部恢復
    expect((await shownAt(420)).shown).toEqual([folded, true, true, true, true])
  }
})

test('視窗最小時_有應用圖示的名稱與 M、S 按鈕完整顯示', async ({ page }) => {
  await page.setViewportSize({ width: 620, height: 520 })
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.panel.look.setStyleOption('title', 'both')
    window.panel.selectGroup('ws')
  })
  const problems = () =>
    page.evaluate(() =>
      [...document.querySelectorAll('.strip')].flatMap((strip) => {
        const box = strip.getBoundingClientRect()
        const title = strip.querySelector('.title')!
        const text = title.querySelector('[data-title-text]')!.getBoundingClientRect()
        const last = [...strip.querySelectorAll('button')].at(-1)!.getBoundingClientRect()
        const isCut = text.bottom > title.getBoundingClientRect().bottom + 1
        return isCut || box.bottom - last.bottom < 8 ? [strip.getAttribute('aria-label')] : []
      }),
    )
  await expect(page.locator('.strip').first()).toBeVisible()
  await expect.poll(problems).toEqual([])
})

test('視窗最小時_一個輸出的五支推桿名稱都沒有截斷，分頁不用捲動，清單可以橫向捲到', async ({ panel, page }) => {
  await page.setViewportSize({ width: 400, height: 520 })
  for (const layout of ['tabs', 'list'] as const) {
    await page.evaluate((to) => window.useLayout(to, { direction: 'vertical' }), layout)
    for (const id of ['f1', 'f2', 'f3', 'f4', 'dac']) {
      const channel = page.locator('.view').locator(panel.channel(id))
      if (layout === 'list') await channel.scrollIntoViewIfNeeded()
      await expect(channel, `${layout} ${id}`).toBeInViewport({ ratio: 1 })
      const cut = await channel.locator('[data-title-text]').evaluate((text) => text.scrollWidth - text.clientWidth)
      expect(cut, `${layout} ${id}`).toBeLessThanOrEqual(1)
    }
  }
})

test('按鈕文字太長_縮小顯示的字，視窗放大後恢復', async ({ panel, page }) => {
  const size = () => panel.pad('micall').evaluate((pad) => parseFloat(getComputedStyle(pad).fontSize))
  await page.setViewportSize({ width: 400, height: 520 })
  await page.evaluate(() => window.fakeCore.setPadText('micall', '會議開始前先把所有麥克風靜音'))
  await expect.poll(size).toBeLessThan(14)
  expect(await findProblems(page)).toEqual([])
  await page.setViewportSize({ width: 1400, height: 520 })
  await expect.poll(size).toBe(14)
})

test('視窗縮放後放大_名稱自動恢復', async ({ panel, page }) => {
  await page.evaluate(() => window.useView('overview'))
  await chooseLayout(page, 3)
  await page.setViewportSize({ width: 940, height: 640 })
  const name = panel.channel('f1').locator('[data-title-text]')
  await expect(name).toBeHidden()
  await page.setViewportSize({ width: 1400, height: 640 })
  await expect(name).toBeVisible()
})

test('總覽橫向每列 3 組_預設視窗看得到名稱，更窄時一起只留圖示', async ({ page }) => {
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.panel.look.setStyleOption('title', 'both')
    window.useView('overview')
  })
  await chooseLayout(page, 3)
  /** 名稱的顯示數量，以及被截斷或超出群組的地方。改變大小後要等畫面重新量測。 */
  const measureAt = async (width: number) => {
    await page.setViewportSize({ width, height: 800 })
    return page.evaluate(async () => {
      for (let i = 0; i < 2; i++) await new Promise((done) => requestAnimationFrame(done))
      const titles = [...document.querySelectorAll<HTMLElement>('[data-title-text]')]
      const visible = titles.filter((title) => title.offsetWidth > 0)
      const cut = visible.filter((title) => title.scrollWidth > title.clientWidth + 1)
      const outside = [...document.querySelectorAll('[data-row], [data-row] *')].filter((element) => {
        const box = element.getBoundingClientRect()
        return box.width > 0 && box.right > element.closest('.card')!.getBoundingClientRect().right
      })
      const shown = visible.length === titles.length ? '全部' : visible.length === 0 ? '圖示' : '部分'
      return { shown, problems: [...cut.map((title) => title.innerText), ...outside.map((e) => e.className)] }
    })
  }
  // 推桿剩約 150 與 130px，都還容易操作
  for (const width of [1180, 1120]) {
    expect(await measureAt(width), String(width)).toEqual({ shown: '全部', problems: [] })
  }
  expect(await measureAt(940)).toEqual({ shown: '圖示', problems: [] })
})

test('只用鍵盤_能走到每一種操作', async ({ page }) => {
  const reached = new Set<string>()
  for (let i = 0; i < 60; i++) {
    await page.keyboard.press('Tab')
    reached.add(
      await page.evaluate(() => {
        const element = document.activeElement!
        return element.getAttribute('role') ?? (element.getAttribute('aria-label') || element.textContent!.trim())
      }),
    )
  }
  const channel = ['slider', '麥克風', '麥克風 dB', '麥克風 靜音', '麥克風 獨奏']
  const others = ['視窗保持在最上層', '總輸出 靜音', 'Topping DAC', '所有輸出靜音', '清單', '橫向', '排法與推桿樣式', '編輯版面', '設定', '訊息']
  for (const target of [...channel, ...others]) expect([...reached]).toContain(target)
})

test.describe('沒有聲音時', () => {
  for (const scale of [1, 1.25, 1.5, 2]) {
    test.describe(`縮放 ${scale * 100}%`, () => {
      test.use({ deviceScaleFactor: scale, viewport: { width: 983, height: 800 } })

      test('音量表邊緣_沒有漏出漸層的顏色', async ({ page, panel, context }) => {
        await page.evaluate(() => window.fakeCore.holdLevels({}))
        const inspector = await context.newPage()
        for (const style of ['inside', 'beside']) {
          for (const view of ['single', 'overview'] as const) {
            for (const direction of ['vertical', 'horizontal'] as const) {
              await page.evaluate(
                ([s, v, d]) => {
                  window.useStyle(s, { channels: 'split' })
                  window.useView(v, d)
                },
                [style, view, direction] as const,
              )
              await expect(panel.channel('f1')).toBeVisible()
              const areas = await page.locator('.meter').evaluateAll((meters) =>
                meters.map((meter) => {
                  const { left, top, width, height } = meter.getBoundingClientRect()
                  return { left, top, width, height }
                }),
              )
              await page.locator('.cap, .rail, .zero, .ticks, .peak').evaluateAll((elements) => {
                for (const element of elements) (element as HTMLElement).style.visibility = 'hidden'
              })
              const image = await page.screenshot()
              const leaks = await inspector.evaluate(countLeaks, { image: image.toString('base64'), areas, scale })
              expect(leaks, `${style} ${view} ${direction}`).toBe(0)
            }
          }
        }
      })
    })
  }
})

/** 在另一個頁面讀取像素，數出音量表範圍內偏紅、黃、綠的點。 */
async function countLeaks(input: {
  image: string
  areas: { left: number; top: number; width: number; height: number }[]
  scale: number
}): Promise<number> {
  const bytes = Uint8Array.from(atob(input.image), (character) => character.charCodeAt(0))
  const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }))
  const context = new OffscreenCanvas(bitmap.width, bitmap.height).getContext('2d')!
  context.drawImage(bitmap, 0, 0)
  let leaks = 0
  for (const { left, top, width, height } of input.areas) {
    const [x, y] = [Math.floor(left * input.scale), Math.floor(top * input.scale)]
    const [w, h] = [Math.ceil(width * input.scale), Math.ceil(height * input.scale)]
    if (w <= 0 || h <= 0 || y + h > bitmap.height || x + w > bitmap.width) continue
    const { data } = context.getImageData(x, y, w, h)
    for (let i = 0; i < data.length; i += 4) if (Math.max(data[i], data[i + 1]) - data[i + 2] > 12) leaks++
  }
  return leaks
}

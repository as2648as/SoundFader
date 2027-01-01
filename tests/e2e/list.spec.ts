/** 內建的「清單」：選輸出、同時顯示、收合分段、直接調整音量與寬度。 */
import type { Locator, Page } from '@playwright/test'
import { arranged, expect, painted, test } from './fixtures.ts'

const LIST = 'soundfader.layouts/list'
const LANGUAGES = ['zh-TW', 'zh-CN', 'ja', 'en'] as const

test.use({ viewport: { width: 1240, height: 860 } })

const list = (page: Page) => page.locator('.list')
const row = (page: Page, id: string) => list(page).locator(`[data-output=${id}]`)
const name = (page: Page, id: string) => row(page, id).locator('.name')
const edge = (page: Page) => page.getByRole('separator', { name: '拖曳調整清單寬度，雙擊還原' })
const heading = (page: Page, plugin: string) => list(page).getByRole('button', { name: new RegExp(`^${plugin}：`) })

const addManyOutputs = (page: Page) =>
  page.evaluate(() => {
    window.fakeCore.addManyOutputs()
    window.panel.selectGroup('dac')
  })

/** 主畫面正在顯示的輸出，由上往下、由左到右。 */
async function shown(page: Page) {
  await arranged(page)
  return page.evaluate(() => {
    const cards = [...document.querySelectorAll<HTMLElement>('main .card')]
    return cards.length > 0 ? cards.map((one) => one.dataset.group) : [window.panel.selectedGroup?.id]
  })
}

const marked = (page: Page) =>
  list(page).locator('.name[aria-pressed=true]').evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.name))

const saved = (page: Page) =>
  page.evaluate(async (layout) => (await window.fakeCore.request('state.get', {})).layoutShared[layout], LIST)

const width = (page: Page) => list(page).evaluate((element) => element.getBoundingClientRect().width)
const savedWidth = (page: Page) =>
  page.evaluate(async (layout) => (await window.fakeCore.request('state.get', {})).settings.layoutOptions[layout]?.listWidth, LIST)

/** 按住分隔線左右拖曳；回傳放開的函式。 */
async function dragEdge(page: Page, dx: number) {
  const box = (await edge(page).boundingBox())!
  await page.mouse.move(box.x, box.y + 100)
  await page.mouse.down()
  await page.mouse.move(box.x + dx, box.y + 100, { steps: 4 })
  return () => page.mouse.up()
}

test.describe('選擇要看的輸出', () => {
  test('按名稱或整列的空白處_只看那一個，其他的收起', async ({ panel, page }) => {
    await name(page, 'win').click()
    await expect(page.locator('main [data-channel=f5]')).toBeVisible()
    await expect(page.locator('main [data-channel=f1]')).toHaveCount(0)
    expect(await marked(page)).toEqual(['win'])
    const box = (await row(page, 'phone').boundingBox())!
    await page.mouse.click(box.x + box.width - 2, box.y + 2)
    await expect(panel.channel('f11')).toBeVisible()
    expect(await marked(page)).toEqual(['phone'])
  })

  test('按 ＋ 同時顯示兩個、按 － 收起_依清單順序排列並存檔，剩一個時恢復成只看一個', async ({ page }) => {
    await row(page, 'vmic').hover()
    await page.getByRole('button', { name: '同時顯示「虛擬麥克風」' }).click()
    await expect.poll(() => shown(page)).toEqual(['dac', 'vmic'])
    await row(page, 'win').hover()
    await page.getByRole('button', { name: '同時顯示「螢幕」' }).click()
    await expect.poll(() => shown(page)).toEqual(['dac', 'win', 'vmic'])
    expect(await marked(page)).toEqual(['dac', 'win', 'vmic'])
    expect(await saved(page)).toEqual({ version: 1, open: ['dac', 'vmic', 'win'], folded: [] })

    await row(page, 'dac').hover()
    await row(page, 'dac').getByRole('button', { name: '收起「Topping DAC」' }).click()
    await expect.poll(() => shown(page)).toEqual(['win', 'vmic'])
    await row(page, 'win').hover()
    await row(page, 'win').getByRole('button', { name: '收起「螢幕」' }).click()
    await expect.poll(() => shown(page)).toEqual(['vmic'])
    expect(await saved(page)).toBeUndefined()
    // 只剩一個時不能再收起
    await expect(row(page, 'vmic').locator('.toggle')).toHaveCount(0)
  })

  test('同時顯示時按名稱_只留下那一個', async ({ page }) => {
    await page.evaluate((layout) => window.panel.saveShared(layout, { version: 1, open: ['dac', 'win'], folded: [] }), LIST)
    await expect.poll(() => shown(page)).toEqual(['dac', 'win'])
    await name(page, 'win').click()
    await expect.poll(() => shown(page)).toEqual(['win'])
    await expect.poll(() => saved(page)).toBeUndefined()
  })

  test('右鍵選單_沒顯示的可以「同時顯示」，正在同時顯示的可以「收起」，只看一個時都沒有', async ({ page }) => {
    const item = (text: string) => page.getByRole('menuitem', { name: text, exact: true })
    await name(page, 'dac').click({ button: 'right' })
    await expect(page.getByRole('menu')).toBeVisible()
    await expect(item('同時顯示')).toHaveCount(0)
    await expect(item('收起')).toHaveCount(0)
    await page.keyboard.press('Escape')
    await name(page, 'win').click({ button: 'right' })
    await item('同時顯示').click()
    await expect.poll(() => shown(page)).toEqual(['dac', 'win'])
    await name(page, 'win').click({ button: 'right' })
    await item('收起').click()
    await expect.poll(() => shown(page)).toEqual(['dac'])
  })

  test('重新開啟時還記得同時顯示的輸出_全部恢復，不會多出第一個輸出', async ({ page }) => {
    // 介面取得第一份狀態以前，核心就要有上次存的內容
    await page.addInitScript((layout) => {
      let core: typeof window.fakeCore
      Object.defineProperty(window, 'fakeCore', {
        get: () => core,
        set(created: typeof window.fakeCore) {
          core = created
          void core.request('group.arrange', { layout, data: {}, shared: { version: 1, open: ['win', 'phone'], folded: [] } })
        },
      })
    }, LIST)
    await page.reload()
    await expect.poll(() => shown(page)).toEqual(['win', 'phone'])
  })

  test('按上下方向鍵_換成只看上一個或下一個，焦點跟著走並可以循環', async ({ page }) => {
    await name(page, 'dac').focus()
    await page.keyboard.press('ArrowDown')
    await expect(name(page, 'win')).toBeFocused()
    expect(await marked(page)).toEqual(['win'])
    await page.keyboard.press('ArrowUp')
    await page.keyboard.press('ArrowUp')
    await expect(name(page, 'phone')).toBeFocused()
    expect(await marked(page)).toEqual(['phone'])
  })

  test('用 Tab 走過清單_只經過目前那一列的靜音、名稱與音量，接著離開清單', async ({ page }) => {
    await row(page, 'dac').locator('.mute').focus()
    const visited: string[] = []
    for (let presses = 0; presses < 3; presses++) {
      visited.push(await page.evaluate(() => {
        const here = document.activeElement!
        const place = here.closest('[data-output]')?.getAttribute('data-output') ?? '清單外'
        return `${place} ${here.getAttribute('role') ?? here.className.split(' ')[0]}`
      }))
      await page.keyboard.press('Tab')
    }
    expect(visited).toEqual(['dac mute', 'dac name', 'dac slider'])
    await expect(edge(page)).toBeFocused()
  })
})

test.describe('直接調整音量', () => {
  test('同一個聲音_在清單、推桿與每種樣式的音量表都是相同的比例', async ({ page }) => {
    /** 遮罩蓋住沒有聲音的部分，縮放的比例就是蓋住多少。 */
    const covered = (cover: Locator) => cover.evaluate((element) => Number(/\(([\d.]+)\)/.exec((element as HTMLElement).style.transform)![1]))
    await page.evaluate(() => window.fakeCore.holdLevels({ dac: [-51, -51] }))
    // 推桿的刻度上，-51 dB 在 5.4%
    await expect.poll(() => covered(row(page, 'dac').locator('.level .cover'))).toBeCloseTo(0.946, 3)
    for (const [style, direction] of [['inside', 'vertical'], ['beside', 'vertical'], ['meter', 'vertical'], ['knob', 'horizontal']] as const) {
      await page.evaluate(([id, to]) => {
        window.useLayout('list', { direction: to })
        window.panel.updateSettings({ style: `soundfader.styles/${id}` })
      }, [style, direction] as const)
      await expect.poll(() => covered(page.locator('main [data-channel=dac] .cover').first()), style).toBeCloseTo(0.946, 3)
    }
  })

  for (const direction of ['vertical', 'horizontal'] as const) {
    test(`音量表分開 ${direction}_兩端和推桿的行程對齊，0 dB 在同一條線上`, async ({ page }) => {
      await page.evaluate((to) => {
        window.useLayout('list', { direction: to })
        window.panel.updateSettings({ style: 'soundfader.styles/beside' })
        window.fakeCore.holdLevels({ dac: [0, 0] })
      }, direction)
      /** 沿著行程的方向：行程與音量表的頭尾，以及 0 dB 的線與聲音的盡頭。 */
      const places = () =>
        page.locator('main [data-channel=dac]').evaluate((channel, isRow) => {
          const span = (selector: string) => {
            const { left, right, top, bottom } = channel.querySelector(selector)!.getBoundingClientRect()
            return isRow ? [left, right] : [top, bottom]
          }
          return { track: span('.track'), meter: span('.outer-meter'), zero: span('.zero')[0], end: span('.outer-meter .cover')[isRow ? 0 : 1] }
        }, direction === 'horizontal')
      await expect.poll(async () => Math.abs((await places()).zero - (await places()).end)).toBeLessThanOrEqual(2)
      const { track, meter } = await places()
      expect(meter.map(Math.round)).toEqual(track.map(Math.round))
    })
  }

  test('滑鼠指著一列的任何地方_底色都相同；正在顯示的那一列維持選取的底色', async ({ page }) => {
    const color = (id: string) => row(page, id).evaluate((element) => getComputedStyle(element).backgroundColor)
    const parts = ['.mute', '.name', '.toggle', '.volume']
    const seen = async (id: string) => {
      const colors: string[] = []
      for (const part of parts) {
        // 從空白處移過去，前一個部分的底色才不會留著
        await page.mouse.move(5, 5)
        const to = (await row(page, id).locator(part).boundingBox())!
        await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2)
        expect(await row(page, id).locator(`${part}:hover`).count(), `指著 ${part}`).toBe(1)
        colors.push(await color(id))
      }
      return colors
    }
    expect(await seen('win')).toEqual(parts.map(() => 'rgba(255, 255, 255, 0.05)'))
    // 同時顯示兩個，選取的列才有加減鈕
    await row(page, 'win').hover()
    await page.getByRole('button', { name: '同時顯示「螢幕」' }).click()
    await expect.poll(() => shown(page)).toEqual(['dac', 'win'])
    await page.mouse.move(5, 5)
    const selected = await color('dac')
    expect(selected).not.toBe('rgba(0, 0, 0, 0)')
    expect(await seen('dac')).toEqual(parts.map(() => selected))
  })

  test('按清單上的靜音_只切換那個輸出的靜音，不換主畫面', async ({ panel, page }) => {
    const mute = row(page, 'win').locator('.mute')
    await mute.click()
    await expect(mute).toHaveAttribute('aria-pressed', 'true')
    expect((await panel.core()).faders.win.mute).toBe(true)
    expect(await marked(page)).toEqual(['dac'])
    await page.mouse.move(0, 0)
    await expect(mute).toHaveCSS('color', 'rgb(255, 93, 119)')
    await mute.click()
    await expect.poll(async () => (await panel.core()).faders.win.mute).toBe(false)
  })

  test('在清單的旋鈕滾動或拖曳_只改那個輸出的音量，往上與往右都變大', async ({ panel, page }) => {
    const knob = row(page, 'win').getByRole('slider')
    const before = (await panel.coreLevel('win')) as number
    await knob.hover()
    await page.mouse.wheel(0, 100)
    await expect.poll(() => panel.coreLevel('win')).toBe(before - 1)
    const box = (await knob.boundingBox())!
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
    for (const [dx, dy, isLouder] of [[0, -20, true], [-20, 0, false], [20, 0, true], [0, 20, false]] as const) {
      const from = (await panel.coreLevel('win')) as number
      await page.mouse.move(x, y)
      await page.mouse.down()
      await page.mouse.move(x + dx, y + dy, { steps: 4 })
      await page.mouse.up()
      const change = ((await panel.coreLevel('win')) as number) - from
      expect(isLouder ? change > 0 : change < 0, `${dx} ${dy}：${change}`).toBe(true)
    }
    expect(await marked(page)).toEqual(['dac'])
  })

  for (const layout of ['list', 'tabs'])
    test(`${layout} 來源過載但總輸出沒有_不標示輸出；總輸出超過 0 dBFS 才標示`, async ({ panel, page }) => {
      await page.evaluate((to) => window.useLayout(to), layout)
      const output = page.locator('[data-output=dac]')
      await page.evaluate(() => window.fakeCore.holdLevels({ f2: [3, 3], dac: [0, 0] }))
      await expect(panel.channel('f2')).toHaveAttribute('data-overload')
      await painted(page)
      await expect(output).not.toHaveAttribute('data-overload')
      await page.evaluate(() => window.fakeCore.holdLevels({ dac: [0.1, -20] }))
      await expect(output).toHaveAttribute('data-overload')
      await expect(panel.channel('f2')).not.toHaveAttribute('data-overload')
    })

  test('收合的段落_裡面的總輸出過載才標示段落', async ({ page }) => {
    await addManyOutputs(page)
    await page.evaluate(() => window.fakeCore.holdLevels({ w5: [3, 3], ws2: [-3, -3] }))
    await heading(page, 'Windows').click()
    await expect(row(page, 'ws2')).toHaveCount(0)
    await painted(page)
    await expect(heading(page, 'Windows')).not.toHaveAccessibleName(/過載/)
    await page.evaluate(() => window.fakeCore.holdLevels({ ws2: [3, 3] }))
    await expect(heading(page, 'Windows')).toHaveAccessibleName(/過載/)
  })
})

test.describe('分段', () => {
  test('兩個插件都有輸出_依插件分段；只有一個時不顯示分段標題', async ({ page }) => {
    await expect(list(page).locator('[aria-expanded]')).toHaveCount(0)
    await addManyOutputs(page)
    await expect(list(page).locator('[aria-expanded]')).toHaveText(['Matrix', 'Windows'])
    expect(await list(page).locator('.section').evaluateAll((all) => all.map((one) => one.childElementCount))).toEqual([7, 5])
  })

  test('收合一段_只留下正在顯示的並寫出收起幾個，存檔後再展開恢復', async ({ page }) => {
    await addManyOutputs(page)
    await heading(page, 'Matrix').click()
    const rows = () => list(page).locator('.section').first().locator('[data-output]').evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.output))
    await expect.poll(rows).toEqual(['dac'])
    await expect(heading(page, 'Matrix')).toHaveText(/Matrix\s*6/)
    await expect(heading(page, 'Matrix')).toHaveAttribute('aria-expanded', 'false')
    expect(await saved(page)).toEqual({ version: 1, open: [], folded: ['matrix'] })
    await heading(page, 'Matrix').press('Enter')
    await expect.poll(async () => (await rows()).length).toBe(7)
    await expect.poll(() => saved(page)).toBeUndefined()
  })
})

test.describe('名稱與圖示', () => {
  test('名稱有括號_只顯示括號前，提示與無障礙名稱是完整名稱', async ({ page }) => {
    await addManyOutputs(page)
    const full = 'XV272U (NVIDIA High Definition Audio)'
    await expect(name(page, 'win')).toHaveAccessibleName(full)
    await expect(name(page, 'win').locator('.text')).toHaveText('XV272U')
    await expect(row(page, 'win')).toHaveAttribute('title', /XV272U \(NVIDIA High Definition Audio\)/)
  })

  test('同一個插件有縮短後同名的輸出_清單、分頁與群組標題都顯示完整名稱', async ({ page }) => {
    const names = ['喇叭 (Realtek Audio)', '喇叭 (USB DAC)', '虛擬麥克風', '手機']
    await page.evaluate(([first, second]) => {
      window.fakeCore.setDeviceName('dac', first)
      window.fakeCore.setDeviceName('win', second)
    }, names)
    await expect(list(page).locator('.text')).toHaveText(names)
    await page.evaluate(() => window.useLayout('tabs'))
    await expect(page.getByRole('tab').locator('.name')).toHaveText(names)
    await page.evaluate(() => window.useView('overview'))
    await page.evaluate(() => window.useLayout('flow'))
    await expect(page.locator('.group-title h3')).toHaveText(names)
  })

  test('替總輸出選圖示_清單與分頁都換成同一個', async ({ page }) => {
    const path = (element: Locator) => element.locator('svg path').first().getAttribute('d')
    const before = await path(row(page, 'dac').locator('.mute'))
    await page.evaluate(() => window.fakeCore.setIcon('dac', 'star'))
    await expect.poll(() => path(row(page, 'dac').locator('.mute'))).not.toBe(before)
    const star = await path(row(page, 'dac').locator('.mute'))
    await page.evaluate(() => {
      window.panel.look.setStyleOption('title', 'both')
      window.useLayout('tabs')
    })
    expect(await path(page.locator('[role=tab][data-output=dac]'))).toBe(star)
  })
})

test.describe('寬度', () => {
  test('拖曳邊線_畫面立即改變，放開才存檔', async ({ page }) => {
    const release = await dragEdge(page, 60)
    await expect.poll(() => width(page)).toBe(250)
    expect(await savedWidth(page)).toBeUndefined()
    await release()
    await expect.poll(() => savedWidth(page)).toBe(250)
    expect(await width(page)).toBe(250)
  })

  test('拖曳超過範圍_最寬 320，太窄時只留圖示與小字，雙擊還原', async ({ page }) => {
    await (await dragEdge(page, 500))()
    await expect.poll(() => width(page)).toBe(320)
    await (await dragEdge(page, -240))()
    await expect.poll(() => width(page)).toBe(64)
    await edge(page).dblclick({ position: { x: 0, y: 100 } })
    await expect.poll(() => width(page)).toBe(190)
  })

  test('清單變窄_先收起音量，再把名稱放到圖示下面；靜音一直都在', async ({ page }) => {
    const look = async (listWidth: number) => {
      await page.evaluate((to) => window.useLayout('list', { listWidth: to }), listWidth)
      await expect.poll(() => width(page)).toBe(listWidth)
      const [mute, text] = [(await row(page, 'win').locator('.mute').boundingBox())!, (await row(page, 'win').locator('.text').boundingBox())!]
      return { volume: await row(page, 'win').locator('.volume').isVisible(), below: text.y >= mute.y + mute.height - 5 }
    }
    expect(await look(190)).toEqual({ volume: true, below: false })
    expect(await look(150)).toEqual({ volume: true, below: false })
    expect(await look(130)).toEqual({ volume: false, below: false })
    expect(await look(64)).toEqual({ volume: false, below: true })
  })

  test('清單在右側_往左拖曳與按左方向鍵都變寬', async ({ page }) => {
    await page.evaluate(() => window.useLayout('list', { side: 'right' }))
    const left = (selector: string) => page.locator(selector).evaluate((element) => element.getBoundingClientRect().left)
    expect(await left('.list')).toBeGreaterThan(await left('main'))
    await (await dragEdge(page, -40))()
    await expect.poll(() => width(page)).toBe(230)
    await edge(page).press('ArrowLeft')
    await expect.poll(() => width(page)).toBe(240)
    await edge(page).press('ArrowRight')
    await expect.poll(() => savedWidth(page)).toBe(230)
  })

  test('視窗太窄只能留圖示_拖曳與方向鍵不會蓋掉原本的寬度，放大後恢復', async ({ page }) => {
    await page.setViewportSize({ width: 460, height: 640 })
    await expect.poll(() => width(page)).toBe(64)
    await (await dragEdge(page, 40))()
    await edge(page).press('ArrowRight')
    expect(await savedWidth(page)).toBeUndefined()
    await page.setViewportSize({ width: 900, height: 640 })
    await expect.poll(() => width(page)).toBe(190)
  })
})

/** 超出視窗或所在區塊的內容；內容區要直向捲動才看得完時也算。 */
async function findOverflow(page: Page) {
  await painted(page)
  return page.evaluate(() => {
    const problems: string[] = []
    const inside = (outer: Element, selector: string) => {
      const limit = outer.getBoundingClientRect()
      for (const element of outer.querySelectorAll(selector)) {
        const box = element.getBoundingClientRect()
        if (box.width > 0 && (box.left < limit.left - 1 || box.right > limit.right + 1)) problems.push(`${element.className} ${element.textContent!.trim()}`)
      }
    }
    inside(document.querySelector('.app')!, 'footer button, .list, .content')
    inside(document.querySelector('.content')!, '[data-pad]')
    inside(document.querySelector('.list')!, '[data-output], .name, .mute, .volume')
    return problems
  })
}

test('十二個輸出、最小的視窗_選到最後一個時捲到看得見，且不蓋住狀態列', async ({ page }) => {
  await page.setViewportSize({ width: 400, height: 428 })
  await addManyOutputs(page)
  await page.evaluate(() => window.panel.selectGroup('ws5'))
  await expect(row(page, 'ws5')).toBeInViewport({ ratio: 1 })
  const [last, footer] = [(await row(page, 'ws5').boundingBox())!, (await page.locator('footer').boundingBox())!]
  expect(last.y + last.height).toBeLessThanOrEqual(footer.y)
})

for (const language of LANGUAGES) {
  test(`語言 ${language}_清單在兩側、各種視窗與方向都不超出`, async ({ page }) => {
    await page.evaluate((to) => window.panel.updateSettings({ language: to }), language)
    await addManyOutputs(page)
    for (const side of ['left', 'right'] as const) {
      for (const w of [400, 620, 820, 1180]) {
        await page.setViewportSize({ width: w, height: 520 })
        for (const direction of ['vertical', 'horizontal'] as const) {
          await page.evaluate(([to, d]) => window.useLayout('list', { side: to, direction: d }), [side, direction] as const)
          expect(await findOverflow(page), `${side} ${w} ${direction}`).toEqual([])
        }
      }
    }
  })
}

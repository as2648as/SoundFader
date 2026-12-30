/** 操作由主程式負責，所以每一種樣式、每個方向的結果都要相同。 */
import { expect, painted, test, type PanelPage } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

/** 把同一支推桿的每種操作做一次，記下核心最後的狀態。 */
async function operate(panel: PanelPage, horizontal: boolean) {
  const { page } = panel
  const fader = panel.slider('f1')
  const steps: [name: string, db: number, mute: boolean, solo: boolean][] = []
  const record = async (name: string) => {
    await painted(page)
    const { db, mute, solo } = (await panel.core()).faders.f1
    steps.push([name, db as number, mute as boolean, solo])
  }
  /** 整段行程的長度。 */
  const travel = await fader.evaluate((element, isHorizontal) => {
    const style = getComputedStyle(element)
    const own = parseFloat(style.getPropertyValue('--drag-length'))
    const [start, end] = isHorizontal ? [style.paddingLeft, style.paddingRight] : [style.paddingTop, style.paddingBottom]
    const { width, height } = element.getBoundingClientRect()
    return own || (isHorizontal ? width : height) - parseFloat(start) - parseFloat(end)
  }, horizontal)
  const drag = async (part: number) => {
    const move = await panel.grab('f1')
    await move(horizontal ? travel * part : 0, horizontal ? 0 : -travel * part)
    await page.mouse.up()
  }

  await drag(0.25)
  const dragged = (await panel.core()).faders.f1.db as number
  await page.keyboard.down('Shift')
  await drag(-0.5)
  await page.keyboard.up('Shift')
  const fine = (await panel.core()).faders.f1.db as number

  await fader.dblclick()
  await record('雙擊')
  for (const key of ['ArrowDown', 'ArrowDown', 'Shift+ArrowUp', 'PageDown', 'Home', 'ArrowUp', 'End']) {
    await fader.press(key)
    await record(key)
  }
  await panel.level('f1').fill('-18.5')
  await panel.level('f1').press('Enter')
  await record('輸入數值')
  await fader.hover()
  await page.mouse.wheel(0, -100)
  await record('往上滾')
  await page.mouse.wheel(0, 100)
  await page.mouse.wheel(0, 100)
  await record('往下滾')
  for (const name of ['靜音', '獨奏']) {
    await panel.channel('f1').getByRole('button', { name }).click()
    await record(name)
  }
  return { dragged, fine, steps }
}

test('沒有可以用的樣式而改用備用的_仍能一直拖曳音量', async ({ page, panel }) => {
  await page.evaluate(() => window.fakeCore.request('plugin.disable', { id: 'soundfader.styles' }))
  await expect(panel.channel('f1').locator('.well')).toBeVisible()
  const move = await panel.grab('f1')
  const levels: number[] = []
  for (const dy of [-10, -30, -60]) {
    await move(0, dy)
    await painted(page)
    levels.push((await panel.coreLevel('f1')) as number)
  }
  await page.mouse.up()
  expect(levels[1]).toBeGreaterThan(levels[0])
  expect(levels[2]).toBeGreaterThan(levels[1])
})

for (const direction of ['vertical', 'horizontal'] as const) {
  test(`${direction} 每種樣式_編輯版面時操作推桿不改變聲音，音量表照常跳動，離開後恢復`, async ({ page, panel }) => {
    await page.evaluate((to) => window.useView('single', to), direction)
    const styles = await page.evaluate(() => window.panel.styles.map(({ id }) => id))
    await page.evaluate(() => window.fakeCore.holdLevels(null))
    const sounds = async () => {
      const { faders } = await panel.core()
      return Object.values(faders).map(({ id, db, mute, solo }) => [id, db, mute, solo])
    }
    const before = await sounds()
    const looks = () => panel.frame('f2').evaluate((frame) => frame.innerHTML)
    for (const style of styles) {
      await page.evaluate((id) => window.panel.updateSettings({ style: id }), style)
      await panel.startEditing()
      await painted(page)
      const move = await panel.grab('f1')
      await move(60, -60)
      await page.mouse.up()
      // 標示為不能操作，所以要略過等它能操作的檢查，照樣點下去
      const force = { force: true }
      await panel.slider('f1').dblclick(force)
      for (const key of ['ArrowDown', 'Home', 'End', '0', 'PageUp']) await panel.slider('f1').press(key)
      await page.mouse.wheel(0, -300)
      await panel.level('f1').click(force)
      await page.keyboard.type('-30')
      await page.keyboard.press('Enter')
      for (const name of ['靜音', '獨奏']) {
        await panel.channel('f1').getByRole('button', { name }).click(force)
        await panel.channel('f1').getByRole('button', { name }).press('Enter')
      }
      await painted(page)
      expect(await sounds(), style).toEqual(before)
      const drawn = await looks()
      await expect.poll(looks, style).not.toBe(drawn)
      await page.getByRole('button', { name: '完成' }).click()
    }
    await panel.slider('f1').press('ArrowDown')
    await expect.poll(() => panel.coreLevel('f1')).toBe(-13)
    await panel.level('f1').fill('-20')
    await panel.level('f1').press('Enter')
    await expect.poll(() => panel.coreLevel('f1')).toBe(-20)
    await panel.channel('f1').getByRole('button', { name: '靜音' }).click()
    await expect.poll(async () => (await panel.core()).faders.f1.mute).toBe(true)
  })

  test(`${direction} 每種樣式_拖曳、滾輪、鍵盤、雙擊、輸入數值、靜音與獨奏的結果都相同`, async ({ page, panel }) => {
    await page.evaluate((to) => window.useView('single', to), direction)
    const styles = await page.evaluate(() => window.panel.styles.map(({ id }) => id))
    expect(styles.length).toBeGreaterThan(3)
    const results: [string, Awaited<ReturnType<typeof operate>>][] = []
    for (const style of styles) {
      await page.evaluate((id) => {
        window.panel.updateSettings({ style: id })
        window.panel.setLevel('f1', -12)
        window.panel.setMute('f1', false)
        window.panel.setSolo('f1', false)
      }, style)
      await page.mouse.move(0, 0)
      await painted(page)
      results.push([style, await operate(panel, direction === 'horizontal')])
    }
    const [[, first]] = results
    expect(first.dragged).toBeGreaterThan(-6)
    expect(first.steps.at(-1)).toEqual(['獨奏', expect.any(Number), true, true])
    for (const [style, { dragged, fine, steps }] of results) {
      // 行程的長度不同，滑鼠的位置會有小數誤差
      expect(Math.abs(dragged - first.dragged), style).toBeLessThan(0.5)
      expect(Math.abs(fine - first.fine), style).toBeLessThan(0.5)
      expect(steps, style).toEqual(first.steps)
    }
    // 右鍵與名稱開啟的是同一個選單
    await page.evaluate((id) => window.panel.updateSettings({ style: id }), styles.at(-1)!)
    await panel.channel('f1').locator('[data-title]').click()
    await expect(page.getByRole('menu')).toBeVisible()
  })
}

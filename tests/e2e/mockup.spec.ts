import { expect, test } from '@playwright/test'
import { SCENES } from './scenes.ts'
import { NOW, openPanel, PAGE, screenshotOptions } from './setup.ts'

test.use({ contextOptions: { reducedMotion: PAGE.reducedMotion } })

/**
 * 容許的不同像素數。畫面切換按鈕的圖示在模擬頁偏右 (窄視窗 4px，其他 1px)，正式版改為置中，
 * 這項差異固定佔 310 到 396 與 108 個像素；其餘是音量表邊緣的平滑差異。
 */
const usualPixels = (width: number) => (width <= 440 ? 400 : 200)

for (const { name, width, height, levels, ours, click, withoutToolbar, allowedPixels = usualPixels(width) } of SCENES) {
  test(`畫面 ${name}_和模擬頁一致`, async ({ page }) => {
    await page.setViewportSize({ width, height })
    await page.clock.setFixedTime(NOW)
    await openPanel(page, levels)
    await page.evaluate(ours)
    if (click) await page.click(click.ours, { button: click.button })
    await page.mouse.move(0, 0)
    await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
    await expect(page).toHaveScreenshot(`${name}.png`, {
      ...screenshotOptions,
      mask: withoutToolbar ? [page.locator('footer')] : [],
      maxDiffPixels: allowedPixels,
      threshold: 0.03,
    })
  })
}

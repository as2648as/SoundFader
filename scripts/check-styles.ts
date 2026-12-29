/** 在瀏覽器裡用和內建樣式相同的合格測試檢查樣式插件。 */
import type { Page } from '@playwright/test'
import { parseAst } from 'vite'
import { pathToFileURL } from 'node:url'
import type {} from '../ui/style-plugins/check/page.ts'
import { STYLE_CHECK_FILE } from './build-preview.ts'

export interface Finding {
  name: string
  problems: string[]
}

/** 一項檢查這麼久都沒有結果，就當成不會結束。 */
const STUCK_MS = 60_000
/** 更新這麼多次音量，每次一個畫面。 */
const MOVES = 20

/** 主程式只提供 `plugin.json` 寫的那一個檔案，所以不能再匯入別的。 */
export function importsOf(code: string): string[] {
  return parseAst(code).body.flatMap((node) =>
    'source' in node && node.source ? [`匯入了「${String(node.source.value)}」，要打包成一個檔案`] : [],
  )
}

/** `code` 是建置後的模組；null 是主程式的備用樣式。`page` 用完後停在檢查用的頁面。 */
export async function checkStyles(page: Page, plugin: string, code: string | null, stuckMs = STUCK_MS): Promise<Finding[]> {
  const findings: Finding[] = []
  /** 停住時後面的都不能再檢查。 */
  const attempt = async (name: string, run: () => Promise<string[]>): Promise<boolean> => {
    let timer: NodeJS.Timeout | undefined
    const stuck = new Promise<null>((resolve) => (timer = setTimeout(() => resolve(null), stuckMs)))
    try {
      const problems = await Promise.race([run(), stuck])
      findings.push({ name, problems: problems ?? [`超過 ${stuckMs / 1000} 秒沒有結果，可能是無窮迴圈`] })
      return problems !== null
    } catch (error) {
      findings.push({ name, problems: [String(error).split('\n')[0].replace(/^(Error: )?page\.evaluate: (Error: )?/, '')] })
      return true
    } finally {
      clearTimeout(timer)
    }
  }

  const session = await page.context().newCDPSession(page)
  await session.send('Performance.enable')
  const layouts = async () => {
    const { metrics } = await session.send('Performance.getMetrics')
    return metrics.find(({ name }) => name === 'LayoutCount')!.value
  }

  await page.setViewportSize({ width: 1620, height: 1400 })
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  await page.goto(pathToFileURL(STYLE_CHECK_FILE).href)
  let styles: string[] = []
  const loads = await attempt('載入樣式', async () => {
    const imports = code === null ? [] : importsOf(code)
    if (imports.length === 0) styles = await page.evaluate(([id, text]) => window.styleCheck.load(id!, text), [plugin, code])
    return imports
  })
  if (!loads) return findings

  const checks = await page.evaluate(() => window.styleCheck.names())
  for (const [index, style] of styles.entries()) {
    for (const [number, name] of checks.entries()) {
      const goes = await attempt(`${style}：${name}`, () => page.evaluate(([a, b]) => window.styleCheck.run(a, b), [index, number]))
      if (!goes) return findings
    }
    await attempt(`${style}：音量改變_不會重新計算版面`, async () => {
      const problems: string[] = []
      for (const options of await page.evaluate((at) => window.styleCheck.optionNames(at), index)) {
        await page.evaluate(([at, name]) => window.styleCheck.prepareMeters(at as number, name as string), [index, options])
        const before = await layouts()
        await page.evaluate((times) => window.styleCheck.moveMeters(times), MOVES)
        const count = (await layouts()) - before
        // 每次都重新計算才是問題；剛放上時還會有一兩次
        if (count > MOVES / 4) problems.push(`${options}：更新 ${MOVES} 次音量，重新計算了 ${count} 次版面`)
      }
      return problems
    })
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await attempt(`${style}：系統關閉動畫_沒有持續變化與轉場`, () => page.evaluate((at) => window.styleCheck.checkStill(at), index))
    await page.emulateMedia({ reducedMotion: 'no-preference' })
  }
  return findings
}

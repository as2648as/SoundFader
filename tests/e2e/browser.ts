import { existsSync, readdirSync } from 'node:fs'
import path from 'node:path'
import type { LaunchOptions } from '@playwright/test'

/**
 * GitHub 的 Windows 是伺服器版，字型和一般電腦不同，和模擬頁的截圖一定對不上，所以只在那裡略過。
 * 不能用 CI 判斷：有些終端機與 AI 工具在一般電腦也會設定它。
 */
export const ON_GITHUB = process.env.GITHUB_ACTIONS === 'true'

/** 文字一律用灰階平滑；彩色平滑會隨圖層改變，同樣的畫面也會截出不同結果。 */
const args = ['--disable-lcd-text']

/**
 * 使用電腦已有的 Edge，不下載瀏覽器。
 * 沒有安裝 Edge 瀏覽器時，改用 WebView2 更新時一起安裝的 EdgeCore，它和正式程式的 WebView2 是同一個版本。
 */
export function edge(): LaunchOptions {
  const roots = [process.env['ProgramFiles(x86)'], process.env.ProgramFiles, process.env.LOCALAPPDATA]
    .filter((root) => root !== undefined)
    .map((root) => path.join(root, 'Microsoft'))
  const installed = roots.some((root) => existsSync(path.join(root, 'Edge/Application/msedge.exe')))
  if (installed) return { channel: 'msedge', args }

  for (const root of roots) {
    const core = path.join(root, 'EdgeCore')
    if (!existsSync(core)) continue
    const newest = readdirSync(core)
      .filter((version) => existsSync(path.join(core, version, 'msedge.exe')))
      .sort((a, b) => a.localeCompare(b, 'en', { numeric: true }))
      .at(-1)
    if (newest) return { executablePath: path.join(core, newest, 'msedge.exe'), args }
  }
  throw new Error('找不到 Edge 或 WebView2，無法執行介面測試')
}

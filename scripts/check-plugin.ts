// 檢查一個插件資料夾：pnpm check:plugin <插件資料夾> [--change-values]
// plugin.json、語言檔與裝置由 sf-plugin-check 檢查，排法與樣式在這裡檢查。
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { Worker } from 'node:worker_threads'
import { chromium } from '@playwright/test'
import { edge } from '../tests/e2e/browser.ts'
import { buildStyleCheck } from './build-preview.ts'
import type { Message, Start } from './check-layouts-worker.ts'
import { checkStyles, importsOf, type Finding } from './check-styles.ts'

/** 一次排列這麼久都沒有結果，就當成不會結束；SoundFader 裡超過 500 毫秒就會停用。 */
const STUCK_MS = 5000
/** 同一種原因通常會在很多情境出現，列幾個就看得出規律。 */
const SHOWN = 5

/** 用和內建排法相同的合格測試檢查；在另一個執行緒執行，無窮迴圈才停得下來。 */
export async function checkLayouts(plugin: string, code: string, stuckMs = STUCK_MS): Promise<Finding[]> {
  const loading = '載入排法'
  try {
    const problems = importsOf(code)
    if (problems.length > 0) return [{ name: loading, problems }]
  } catch (error) {
    return [{ name: loading, problems: [String(error)] }]
  }

  const beats = new Int32Array(new SharedArrayBuffer(4))
  const worker = new Worker(new URL('./check-layouts-worker.ts', import.meta.url), {
    workerData: { plugin, code, beats } satisfies Start,
  })
  const findings: Finding[] = []
  let current = loading
  let timer: NodeJS.Timeout | undefined
  const failure = await new Promise<string | null>((resolve) => {
    let last = -1
    timer = setInterval(() => {
      const now = Atomics.load(beats, 0)
      if (now === last) resolve(`超過 ${stuckMs / 1000} 秒沒有結果，可能是無窮迴圈`)
      last = now
    }, stuckMs)
    worker.on('message', (message: Message) => {
      if ('running' in message) current = message.running
      else findings.push(message)
    })
    worker.on('error', (error) => resolve(String(error)))
    worker.on('exit', () => resolve(null))
  })
  clearInterval(timer)
  await worker.terminate()
  return failure === null ? findings : [...findings, { name: current, problems: [failure] }]
}

/** 排版和 sf-plugin-check 相同。 */
function print({ name, problems }: Finding) {
  console.log(`${problems.length === 0 ? '通過  ' : '不符合'}  ${name}`)
  for (const problem of problems.slice(0, SHOWN)) console.log(`        - ${problem}`)
  if (problems.length > SHOWN) console.log(`        - 還有 ${problems.length - SHOWN} 個`)
}

function summarize(title: string, noun: string, findings: Finding[]) {
  console.log(`\n${title}`)
  findings.forEach(print)
  const failed = findings.some(({ problems }) => problems.length > 0)
  console.log(`結果：${noun}${failed ? '不符合規則' : '可以使用'}`)
  if (failed) process.exitCode = 1
}

/** 樣式要真的畫出來才能檢查，使用電腦已有的 Edge 或 WebView2。 */
async function checkInBrowser(plugin: string, code: string): Promise<Finding[]> {
  await buildStyleCheck()
  const browser = await chromium.launch({ ...edge(), headless: true })
  try {
    return await checkStyles(await browser.newPage(), plugin, code)
  } finally {
    await browser.close()
  }
}

interface Manifest {
  id: string
  layouts?: string
  styles?: string
}

async function main([folder, ...options]: string[]) {
  if (!folder || folder.startsWith('-')) throw new Error('用法：pnpm check:plugin <插件資料夾> [--change-values]')
  const dir = path.resolve(folder)
  const root = path.dirname(import.meta.dirname)
  try {
    execFileSync('cargo', ['run', '--quiet', '--locked', '-p', 'sf-plugin-check', '--', dir, ...options], {
      cwd: root,
      stdio: 'inherit',
    })
  } catch {
    // 原因已經印出來了
    process.exitCode = 1
    return
  }
  const { id, layouts, styles }: Manifest = JSON.parse(readFileSync(path.join(dir, 'plugin.json'), 'utf8'))
  const read = (file: string) => readFileSync(path.join(dir, file), 'utf8')
  if (layouts) summarize('總覽的排法', '排法', await checkLayouts(id, read(layouts)))
  if (styles) summarize('推桿的樣式', '樣式', await checkInBrowser(id, read(styles)))
}

if (import.meta.main) await main(process.argv.slice(2))

// 檢查一個插件資料夾：pnpm check:plugin <插件資料夾> [--change-values]
// plugin.json、語言檔與裝置由 sf-plugin-check 檢查，排法在這裡檢查。
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { Worker } from 'node:worker_threads'
import { parseAst } from 'vite'
import type { Message, Start } from './check-layouts-worker.ts'

/** 一次排列這麼久都沒有結果，就當成不會結束；SoundFader 裡超過 500 毫秒就會停用。 */
const STUCK_MS = 5000
/** 同一種原因通常會在很多情境出現，列幾個就看得出規律。 */
const SHOWN = 5

export interface Finding {
  name: string
  problems: string[]
}

/** 主程式只提供 `plugin.json` 寫的那一個檔案，所以不能再匯入別的。 */
function importsOf(code: string): string[] {
  return parseAst(code).body.flatMap((node) =>
    'source' in node && node.source ? [`匯入了「${String(node.source.value)}」，要打包成一個檔案`] : [],
  )
}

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
  const { id, layouts } = JSON.parse(readFileSync(path.join(dir, 'plugin.json'), 'utf8')) as { id: string; layouts?: string }
  if (!layouts) return
  const findings = await checkLayouts(id, readFileSync(path.join(dir, layouts), 'utf8'))
  console.log('\n總覽的排法')
  findings.forEach(print)
  const failed = findings.some(({ problems }) => problems.length > 0)
  console.log(failed ? '結果：排法不符合規則' : '結果：排法可以使用')
  if (failed) process.exitCode = 1
}

if (import.meta.main) await main(process.argv.slice(2))

/** 開啟正式版：連到假的 Matrix，留在系統匣，不使用 Windows 音效插件，所以不會動到電腦的聲音與設定。 */
import { chromium, expect, test, type Browser, type Page, type Request } from '@playwright/test'
import { once } from 'node:events'
import { execFileSync, spawn, type ChildProcess } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import path from 'node:path'
import { createInterface } from 'node:readline'
import { buildPlugin, targetDir } from '../../scripts/build-plugin.ts'

const root = path.join(import.meta.dirname, '../..')
const release = path.join(targetDir, 'release')
const program = path.join(release, 'SoundFader.exe')

async function until<T>(check: () => Promise<T | null | undefined>, what: string): Promise<T> {
  const end = Date.now() + 20_000
  while (Date.now() < end) {
    const found = await check()
    if (found) return found
    await new Promise((resolve) => setTimeout(resolve, 50))
  }
  throw new Error(`等不到${what}`)
}

function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = createServer()
    server.on('error', reject)
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address() as { port: number }
      server.close(() => resolve(port))
    })
  })
}

/**
 * 視窗縮在系統匣時，WebView2 每秒只更新一次畫面，每次點擊都要等一兩秒，整個測試容易超過時限。
 * 不限制更新率，操作就和視窗開著時一樣快；但有動畫時會一直重畫，插件的檔案要好幾秒才載入得完。
 */
const BROWSER_ARGS = '--disable-frame-rate-limit --disable-gpu-vsync'

/** 一份設定與一組插件；可以重複開啟。 */
export class World {
  readonly data: string
  readonly #plugins: string
  #matrix: ChildProcess | null = null
  #port = 0
  #open: App | null = null

  /** `isNew` 是還沒有設定檔，和第一次開啟相同。 */
  constructor(test: string, isNew = false) {
    if (!existsSync(program)) throw new Error('找不到正式版，請先執行 pnpm build')
    const dir = path.join(targetDir, 'app-tests', test)
    // 同一個測試重複執行時，上一次的 WebView2 會比程式晚一點結束，這段時間資料夾刪不掉
    rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 })
    this.data = path.join(dir, 'data')
    this.#plugins = path.join(dir, 'plugins')
    mkdirSync(path.join(this.data, 'plugins'), { recursive: true })
    for (const name of ['matrix', 'layouts', 'styles']) {
      cpSync(path.join(release, 'plugins', name), path.join(this.#plugins, name), { recursive: true })
    }
    if (isNew) return
    // 0.1.0 的設定檔，直接開在總覽
    const settings = { language: 'zh-TW', view: 'overview', columns: 2, closeToTray: false, faderStyle: 'split', ticks: false }
    const plugins = ['soundfader.matrix']
    writeFileSync(path.join(this.data, 'settings.json'), JSON.stringify({ version: 1, settings, plugins }))
  }

  /** 已經加入、還沒同意的外部插件，只有一種能力；`script` 是打包好的檔案。 */
  addPlugin(id: string, name: string, ability: 'layouts' | 'styles' | 'widgets', script: string) {
    const dir = path.join(this.data, 'plugins', id)
    mkdirSync(dir, { recursive: true })
    const manifest = { id, name, version: '1.0.0', [ability]: `${ability}.js` }
    writeFileSync(path.join(dir, 'plugin.json'), JSON.stringify(manifest))
    writeFileSync(path.join(dir, `${ability}.js`), script)
  }

  /** 加入範例插件：它有自己的假軟體，推桿可以換到別的輸出。 */
  async addDemo() {
    cpSync(await buildPlugin('demo'), path.join(this.data, 'plugins', 'soundfader.demo'), { recursive: true })
  }

  /** 等設定資料夾裡的檔案存好。 */
  async saved(file: string, text: string) {
    const target = path.join(this.data, file)
    await until(async () => existsSync(target) && readFileSync(target, 'utf8').includes(text), `${file} 存好`)
  }

  async #startMatrix() {
    execFileSync('cargo', ['build', '--quiet', '--locked', '-p', 'sf-matrix-sim'], { cwd: root, stdio: 'inherit' })
    // 主程式依程式名稱偵測 Matrix
    const program = path.join(path.dirname(this.data), 'VBAudioMatrixSim.exe')
    cpSync(path.join(targetDir, 'debug/sf-matrix-sim.exe'), program)
    this.#matrix = spawn(program, { stdio: ['pipe', 'pipe', 'inherit'] })
    const lines = createInterface({ input: this.#matrix.stdout! })
    this.#port = await new Promise((resolve) => {
      lines.on('line', (line) => {
        const port = /:(\d+)$/.exec(line)?.[1]
        if (port) resolve(Number(port))
      })
    })
  }

  async open(): Promise<App> {
    if (!this.#matrix) await this.#startMatrix()
    const debug = await freePort()
    const child = spawn(
      program,
      ['--tray', '--data', this.data, '--plugins', this.#plugins, '--matrix-port', String(this.#port)],
      { stdio: 'ignore', env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${debug} ${BROWSER_ARGS}` } },
    )
    this.#open = await App.connect(child, debug)
    return this.#open
  }

  async close() {
    const result = test.info()
    if (this.#open && result.status !== result.expectedStatus) {
      const file = result.outputPath('plugin-files.txt')
      writeFileSync(file, this.#open.files.join('\n'))
      await result.attach('插件的檔案', { path: file })
      // 下一次執行會清掉設定資料夾，所以先留下來
      for (const name of ['session.json', 'settings.json', 'messages.json', 'logs']) {
        const from = path.join(this.data, name)
        if (existsSync(from)) cpSync(from, result.outputPath('data', name), { recursive: true })
      }
      // 畫面停住時截不到
      await this.#open.page.screenshot({ path: result.outputPath('screen.png'), timeout: 5000 }).catch(() => {})
    }
    await this.#open?.kill()
    this.#matrix?.kill()
  }
}

export class App {
  page: Page
  /** 載入畫面以後的錯誤，包含被內容安全政策擋下的檔案。 */
  readonly errors: string[] = []
  /** 連上畫面以後，插件的檔案什麼時候要求、完成與回報結果；測試失敗時附在結果裡。 */
  readonly files: string[] = []
  readonly #start = Date.now()
  readonly #child: ChildProcess
  readonly #debug: number
  readonly #ended: Promise<unknown>
  #browser: Browser

  private constructor(child: ChildProcess, debug: number, browser: Browser, page: Page) {
    this.#child = child
    this.#debug = debug
    this.#browser = browser
    this.page = page
    this.#ended = new Promise((resolve) => child.on('exit', resolve))
    this.#watch()
  }

  static async connect(child: ChildProcess, debug: number): Promise<App> {
    return new App(child, debug, ...(await openPage(debug)))
  }

  #watch() {
    this.page.on('pageerror', (error) => this.errors.push(error.message))
    this.page.on('console', (message) => message.type() === 'error' && this.errors.push(message.text()))
    const note = (what: string) => this.files.push(`${Date.now() - this.#start} ms ${what}`)
    const isFile = (request: Request) => new URL(request.url()).hostname === 'plugin.localhost'
    this.page.on('request', (request) => {
      if (isFile(request)) note(`要求 ${request.url()}`)
      if (!request.url().endsWith('/send')) return
      for (const { method, params } of request.postDataJSON().requests) {
        if (method === 'plugin.enable' || method === 'page.module') note(`送出 ${method} ${JSON.stringify(params).slice(0, 200)}`)
      }
    })
    this.page.on('requestfinished', (request) => isFile(request) && note(`完成 ${request.url()}`))
    this.page.on('requestfailed', (request) => isFile(request) && note(`失敗 ${request.url()} ${request.failure()?.errorText}`))
  }

  /** 讓畫面程序當掉，等主程式重新載入。 */
  async crash() {
    const session = await this.#browser.newBrowserCDPSession()
    const pages = async () => {
      const { processInfo } = await session.send('SystemInfo.getProcessInfo')
      return processInfo.filter(({ type }) => type === 'renderer').map(({ id }) => id)
    }
    const old = await pages()
    for (const id of old) process.kill(id)
    await until(async () => (await pages()).some((id) => !old.includes(id)), '重新載入')
    await this.#browser.close().catch(() => {})
    ;[this.#browser, this.page] = await openPage(this.#debug)
    this.#watch()
  }

  /** 等小面板載入完成；它平常藏著。 */
  async openFlyout(): Promise<Page> {
    const page = await until(async () => findPage(this.#browser, (path) => path === FLYOUT), '小面板')
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await page.locator('[data-flyout]').waitFor()
    return page
  }

  /** 重新載入，才能從頭記錄錯誤。 */
  async reload() {
    await this.page.reload()
    await this.page.locator('footer').waitFor()
  }

  /** 按視窗的關閉，正常結束。 */
  async quit() {
    await this.page.locator('header').getByRole('button', { name: '關閉' }).click()
    await this.#ended
    await this.#browser.close().catch(() => {})
  }

  /** 畫面停住時按不到關閉的按鈕，改為直接要求視窗關閉，和從工作列關閉相同。 */
  async closeWindow() {
    await (await this.#prepare(CLOSE))()
  }

  /** 準備好 Windows 關機時送給程式的訊息；呼叫傳回的函式才送出，並等程式結束。只送給這個程式，不會真的關機。 */
  endSession() {
    return this.#prepare(END_SESSION)
  }

  /** 找到視窗要一兩秒，所以先找好，要送出時才不會延遲。 */
  async #prepare(message: Message) {
    const script = spawn('powershell', ['-NoProfile', '-Command', postScript(this.#child.pid!, message)], {
      stdio: ['pipe', 'pipe', 'inherit'],
    })
    const ended = new Promise((resolve) => script.on('exit', resolve))
    const found = await Promise.race([once(script.stdout, 'data'), ended.then(() => null)])
    if (!found) throw new Error('找不到 SoundFader 的視窗')
    return async () => {
      script.stdin.end('\n')
      await this.#ended
      await this.#browser.close().catch(() => {})
    }
  }

  /** 像在工作管理員結束。 */
  async kill() {
    if (this.#child.exitCode === null) this.#child.kill()
    await this.#ended
    await this.#browser.close().catch(() => {})
  }
}

const FLYOUT = '/flyout.html'

const findPage = (browser: Browser, is: (path: string) => boolean) =>
  browser.contexts().flatMap((context) => context.pages()).find((page) => is(new URL(page.url()).pathname))

/** 連上畫面，並等它載入完成。 */
async function openPage(debug: number): Promise<[Browser, Page]> {
  const browser = await until(
    () => chromium.connectOverCDP(`http://127.0.0.1:${debug}`).catch(() => null),
    'WebView2',
  )
  const page = await until(async () => findPage(browser, (path) => path !== FLYOUT), '畫面')
  // 視窗藏在系統匣時畫面會停好幾秒不更新，播到一半的動畫量不到最後的位置
  await page.emulateMedia({ reducedMotion: 'reduce' })
  // 一開始是空白頁，等換到自己的畫面
  await page.locator('footer').waitFor()
  return [browser, page]
}

/** 要送的訊息，以及處理它的視窗；沒寫的不限。 */
interface Message {
  code: number
  type?: string
  title?: string
}
/** WM_CLOSE。 */
const CLOSE: Message = { code: 0x10, title: 'SoundFader' }
/** WM_ENDSESSION。Windows 會送給程式的每個視窗，由 Tao 另外建立的這一個處理。 */
const END_SESSION: Message = { code: 0x16, type: 'Tao Thread Event Target' }

const quoted = (text?: string) => (text ? `'${text}'` : '[NullString]::Value')

/** 找到這個程序的視窗，收到一行輸入後只對它送出訊息。工具視窗不出現在工作列，所以不算；小面板的標題和主視窗相同。 */
const postScript = (pid: number, { code, type, title }: Message) => `
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Win {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string type, string title);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll")] public static extern int GetWindowLongW(IntPtr window, int index);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
}
'@
$window = [IntPtr]::Zero
do {
  $window = [Win]::FindWindowEx([IntPtr]::Zero, $window, ${quoted(type)}, ${quoted(title)})
  $owner = 0
  [void][Win]::GetWindowThreadProcessId($window, [ref]$owner)
} while ($window -ne [IntPtr]::Zero -and ($owner -ne ${pid} -or (${title ? '$true' : '$false'} -and [Win]::GetWindowLongW($window, -20) -band 0x80)))
if ($window -eq [IntPtr]::Zero) { throw '找不到 SoundFader 的視窗' }
'ready'
[void][Console]::In.ReadLine()
[void][Win]::PostMessage($window, ${code}, [IntPtr]1, [IntPtr]::Zero)`

/** 外部插件先不載入時，鈴鐺裡一直有說明與再試一次的按鈕；跳出的訊息只顯示一段時間，晚一點看就沒有了。 */
export async function expectWithheld(page: Page, name: string) {
  const bell = page.locator('[data-opens=messages]')
  await bell.click()
  const message = page.getByRole('dialog', { name: '訊息' }).locator('.message', { hasText: '先不載入外部的排法、樣式與小工具' })
  await expect(message).toContainText(name)
  await expect(message.getByRole('button', { name: '全部再試一次' })).toBeVisible()
  await bell.click()
}

/** 開啟設定的一頁，例如插件的名稱或「樣式」。 */
export async function openPlugin(page: Page, name: string) {
  await page.locator('footer').getByRole('button', { name: '設定' }).click()
  await page.getByRole('tab', { name, exact: true }).click()
}

/** 在設定頁同意並啟用。 */
export async function enable(page: Page, name: string) {
  await openPlugin(page, name)
  await page.getByLabel('啟用').click()
  await page.getByRole('dialog').getByRole('button', { name: '啟用' }).click()
}

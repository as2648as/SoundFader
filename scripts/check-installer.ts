// 安裝檔檢查：更新、中途失敗與移除時，app/installer/hooks.nsh 只刪除該刪的檔案。
// 編譯只含這些步驟的小型安裝檔，在 target/tmp/ 的臨時資料夾裡執行，不會動到已安裝的 SoundFader。
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { chmodSync, copyFileSync, existsSync, globSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { afterEach, beforeEach, test } from 'node:test'
import { targetDir } from './build-plugin.ts'

const root = path.dirname(import.meta.dirname)
const PROGRAM = 'SoundFader.exe'
const LIST = 'installed-files.txt'
const OLD_LIST = 'installed-files.old.txt'
const UNINSTALLER = 'uninstall.exe'
/** NSIS 的安裝檔由腳本停止時的結束代碼。 */
const ABORTED = 2

const [makensis] = globSync(path.join(targetDir, '.tauri/NSIS-*/makensis.exe'))
const [plugins] = globSync(path.join(targetDir, '.tauri/NSIS-plugins/nsis_tauri_utils-*/Plugins/x86-unicode'))
if (!makensis || !plugins) {
  console.error('找不到 makensis，請先執行 pnpm bundle，第一次執行時會下載')
  process.exit(1)
}

/** 每個測試各自的臨時資料夾，與其中的安裝資料夾。 */
let work: string
let folder: string

beforeEach(() => {
  mkdirSync(path.join(targetDir, 'tmp'), { recursive: true })
  work = mkdtempSync(path.join(targetDir, 'tmp/check-installer-'))
  folder = path.join(work, 'app')
})

afterEach(() => rmSync(work, { recursive: true, force: true, maxRetries: 10 }))

function put(file: string, content: string) {
  mkdirSync(path.dirname(file), { recursive: true })
  writeFileSync(file, content)
}

function compile(script: string, defines: Record<string, string>) {
  const options = Object.entries(defines).map(([name, value]) => `-D${name}=${value}`)
  const { status, stdout, stderr } = spawnSync(makensis, ['-V2', '-INPUTCHARSET', 'UTF8', '-OUTPUTCHARSET', 'UTF8', ...options, script], {
    encoding: 'utf8',
  })
  if (status !== 0) throw new Error(`無法編譯 ${script}：\n${stdout}${stderr}`)
}

function run(program: string, ...args: string[]) {
  // NSIS 的 _?= 不能加引號
  const { status, error } = spawnSync(program, args, { windowsVerbatimArguments: true, timeout: 60_000 })
  if (error) throw error
  return status
}

/** 執行 `version` 的安裝檔，檔案內容就是版本名稱；`stopAfter` 是中途失敗前已經寫入的檔案。 */
function setup(version: string, files: string[], stopAfter?: string[]) {
  const source = path.join(work, version)
  mkdirSync(source)
  for (const name of stopAfter ?? [PROGRAM, LIST, ...files]) {
    put(path.join(source, name), name === LIST ? files.map((file) => `${file}\r\n`).join('') : version)
  }
  // 範本會逐一列出這一版的檔案與資料夾來刪除
  const folders = new Set<string>()
  for (const name of files) {
    for (let parent = path.dirname(name); parent !== '.'; parent = path.dirname(parent)) folders.add(parent)
  }
  const remove = path.join(work, `${version}.nsh`)
  writeFileSync(
    remove,
    [
      ...[PROGRAM, LIST, ...files].map((name) => `Delete "$INSTDIR\\${name}"\n`),
      ...[...folders].sort((a, b) => b.length - a.length).map((name) => `RMDir "$INSTDIR\\${name}"\n`),
    ].join(''),
  )
  const program = path.join(work, `${version}-setup.exe`)
  compile(path.join(root, 'scripts/check-installer.nsi'), {
    OUTFILE: program,
    FOLDER: folder,
    PLUGINS: plugins,
    HOOKS: path.join(root, 'app/installer/hooks.nsh'),
    FILES: source,
    REMOVE: remove,
    ...(stopAfter && { STOP: '1' }),
  })
  return run(program)
}

const install = (version: string, files: string[]) => assert.equal(setup(version, files), 0)
const interrupt = (version: string, files: string[], written: string[]) =>
  assert.equal(setup(version, files, written), ABORTED)

const read = (name: string) => readFileSync(path.join(folder, name), 'utf8')

/** 安裝資料夾裡的所有檔案，以及空的資料夾。 */
const remaining = () =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() || readdirSync(path.join(entry.parentPath, entry.name)).length === 0)
    .map((entry) => path.relative(folder, path.join(entry.parentPath, entry.name)))
    .sort()

test('寫入新檔前停止_舊版的檔案都還在', () => {
  const files = ['LICENSE', 'plugins\\old\\old.js', 'plugins\\old\\locales\\en.json']
  install('v1', files)
  interrupt('v2', ['LICENSE'], [])
  for (const name of [PROGRAM, ...files]) {
    assert.ok(existsSync(path.join(folder, name)), `${name} 不見了`)
    assert.equal(read(name), 'v1')
  }
})

test('安裝新版_只刪除新版沒有的檔案與空資料夾', () => {
  install('v1', ['LICENSE', 'plugins\\old\\old.js', 'plugins\\old\\locales\\en.json', 'plugins\\mixed\\old.js'])
  put(path.join(folder, 'plugins\\mixed\\mine.js'), '使用者')
  put(path.join(folder, 'mine.txt'), '使用者')
  install('v2', ['LICENSE', 'plugins\\new\\new.js'])
  assert.deepEqual(
    remaining(),
    [PROGRAM, LIST, UNINSTALLER, 'LICENSE', 'plugins\\new\\new.js', 'plugins\\mixed\\mine.js', 'mine.txt'].sort(),
  )
  assert.equal(read('LICENSE'), 'v2')
  assert.equal(read('mine.txt'), '使用者')
})

test('開機啟動_換掉 0.1.0 為這個程式寫入的，補回移除舊版時刪掉的，其他的不更改', () => {
  const program = `"${path.join(folder, PROGRAM)}"`
  const cases: [now: string, kept: string, next: string][] = [
    [`${program} --tray`, `${program} --tray`, program],
    // 自動更新時不顯示畫面，沒有記下原本的內容
    [`${program} --tray`, '', program],
    ['', `${program} --tray`, program],
    ['', '', ''],
    [program, program, ''],
    ['"D:\\other\\SoundFader.exe" --tray', '"D:\\other\\SoundFader.exe" --tray', ''],
  ]
  for (const [index, [now, kept, next]] of cases.entries()) {
    put(path.join(work, 'startup-now.txt'), now)
    put(path.join(work, 'startup-kept.txt'), kept)
    install(`v${index}`, ['LICENSE'])
    assert.equal(readFileSync(path.join(work, 'startup-next.txt'), 'utf8'), next, `${now} / ${kept}`)
  }
})

test('連續中途失敗後完整安裝_每一版留下的檔案都會清掉', () => {
  install('v1', ['LICENSE', 'plugins\\v1\\v1.js'])
  interrupt('v2', ['LICENSE', 'plugins\\v2\\v2.js'], [PROGRAM, LIST, 'plugins\\v2\\v2.js'])
  interrupt('v3', ['LICENSE', 'plugins\\v3\\v3.js'], [PROGRAM, LIST, 'plugins\\v3\\v3.js'])
  install('v4', ['LICENSE'])
  assert.deepEqual(remaining(), [PROGRAM, LIST, UNINSTALLER, 'LICENSE'].sort())
})

test('留下的舊清單最後一行不完整_其他檔案仍會清掉', () => {
  install('v1', ['old.js', 'LICENSE'])
  put(path.join(folder, OLD_LIST), 'older.js\r\nplugins\\ol')
  put(path.join(folder, 'older.js'), 'v0')
  install('v2', ['LICENSE'])
  assert.deepEqual(remaining(), [PROGRAM, LIST, UNINSTALLER, 'LICENSE'].sort())
})

test('中途失敗後移除_兩版的檔案與清單都會清掉', () => {
  install('v1', ['LICENSE', 'plugins\\v1\\v1.js'])
  interrupt('v2', ['LICENSE', 'plugins\\v2\\v2.js'], [PROGRAM, LIST, 'plugins\\v2\\v2.js'])
  interrupt('v3', ['LICENSE'], [PROGRAM, LIST])
  put(path.join(folder, 'mine.txt'), '使用者')
  // 在原地執行時不能刪除自己
  assert.equal(run(path.join(folder, UNINSTALLER), `_?=${folder}`), 0)
  assert.deepEqual(remaining(), [UNINSTALLER, 'mine.txt'].sort())
})

test('檔名只有大小寫不同_新檔留著', () => {
  install('v1', ['Plugins\\Demo\\Main.JS'])
  install('v2', ['plugins\\demo\\main.js'])
  assert.equal(read('plugins\\demo\\main.js'), 'v2')
})

test('舊清單裡的程式還在執行_結束後刪除', async () => {
  install('v1', ['LICENSE', 'plugins\\old\\old.exe'])
  interrupt('v2', ['LICENSE'], [PROGRAM, LIST])
  const waiting = path.join(work, 'waiting.nsi')
  writeFileSync(waiting, 'Unicode true\nRequestExecutionLevel user\nSilentInstall silent\nOutFile "${OUTFILE}"\nSection\nSleep 60000\nSectionEnd\n')
  compile(waiting, { OUTFILE: path.join(work, 'waiting.exe') })
  const program = path.join(folder, 'plugins\\old\\old.exe')
  copyFileSync(path.join(work, 'waiting.exe'), program)
  const child = spawn(program, { stdio: 'ignore' })
  const exited = once(child, 'exit')
  try {
    await once(child, 'spawn')
    install('v3', ['LICENSE'])
    assert.deepEqual(remaining(), [PROGRAM, LIST, UNINSTALLER, 'LICENSE'].sort())
  } finally {
    child.kill()
    await exited
  }
})

test('清單不能更換_停止安裝，舊版的檔案都還在', () => {
  for (const [version, list] of [['v2', LIST], ['v3', OLD_LIST]]) {
    install(`${version}-old`, ['old.js'])
    put(path.join(folder, OLD_LIST), 'older.js\r\n')
    chmodSync(path.join(folder, list), 0o444)
    assert.equal(setup(version, ['new.js']), ABORTED, list)
    chmodSync(path.join(folder, list), 0o666)
    assert.equal(read(PROGRAM), `${version}-old`)
    assert.equal(read('old.js'), `${version}-old`)
  }
})

test('舊檔刪不掉_留到下次安裝再清', async () => {
  install('v1', ['LICENSE', 'plugins\\old\\old.js'])
  const file = path.join(folder, 'plugins\\old\\old.js')
  // Node 開啟檔案時允許別的程式刪除，所以由 PowerShell 占用
  const holder = spawn('powershell.exe', [
    '-NoProfile',
    '-Command',
    `$file = [IO.File]::Open('${file}', 'Open', 'Read', 'ReadWrite'); 'ready'; [Console]::In.ReadLine()`,
  ])
  const exited = once(holder, 'exit')
  try {
    await once(holder.stdout, 'data')
    install('v2', ['LICENSE'])
    assert.ok(existsSync(file))
  } finally {
    holder.kill()
    await exited
  }
  install('v3', ['LICENSE'])
  assert.deepEqual(remaining(), [PROGRAM, LIST, UNINSTALLER, 'LICENSE'].sort())
})

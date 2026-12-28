// 建置正式版，並產生安裝檔與免安裝版，放在 target/bundle/。
// 有設定 TAURI_SIGNING_PRIVATE_KEY 時，一併簽章並產生更新資訊。
import { execFileSync } from 'node:child_process'
import { copyFileSync, cpSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { buildApp, releaseDir, tauri } from './build-app.ts'
import { targetDir } from './build-plugin.ts'
import { bundleDir, fileNames, finishBundle, KEY } from './release.ts'
import { thirdPartyNotices } from './third-party.ts'
import { readVersion } from './version.ts'

const root = path.dirname(import.meta.dirname)
const PROGRAM = 'SoundFader.exe'
/** 安裝檔更新時依它清掉舊檔案，見 app/installer/hooks.nsh。 */
const FILE_LIST = 'installed-files.txt'

// 建置會執行所有套件的程式，不能讓它們讀到私鑰
const key = process.env[KEY]
delete process.env[KEY]

const version = readVersion()
const names = fileNames(version)
const portable = path.join(targetDir, 'portable')
const files = path.join(portable, 'SoundFader')

await buildApp()

rmSync(portable, { recursive: true, force: true })
rmSync(bundleDir, { recursive: true, force: true })
mkdirSync(files, { recursive: true })
mkdirSync(bundleDir, { recursive: true })
for (const name of [PROGRAM, 'soundfader-mcp.exe', 'plugins']) {
  cpSync(path.join(releaseDir, name), path.join(files, name), { recursive: true })
}
copyFileSync(path.join(root, 'LICENSE'), path.join(files, 'LICENSE'))
writeFileSync(path.join(files, 'THIRD-PARTY-NOTICES.txt'), await thirdPartyNotices())

// Windows 內建的 tar；PATH 裡的可能是不支援 zip 的版本
const tar = path.join(process.env.SystemRoot!, 'System32/tar.exe')
execFileSync(tar, ['-a', '-c', '-f', path.join(bundleDir, names.portable), '-C', portable, 'SoundFader'], {
  stdio: 'inherit',
})

const included = readdirSync(files, { recursive: true, withFileTypes: true })
  .filter((entry) => entry.isFile())
  .map((entry) => path.relative(files, path.join(entry.parentPath, entry.name)))
  .filter((name) => name !== PROGRAM)
const list = path.join(targetDir, FILE_LIST)
writeFileSync(list, included.map((name) => `${name}\r\n`).join(''))
const resources = Object.fromEntries([
  [list, FILE_LIST],
  ...included.map((name) => [path.join(files, name), name.replaceAll('\\', '/')]),
])

// 打包時會在主程式裡記下「這是安裝版」，免安裝版與 target/release 要用沒有改過的
tauri('bundle', '--bundles', 'nsis', '--config', JSON.stringify({ bundle: { active: true, resources } }))
copyFileSync(path.join(files, PROGRAM), path.join(releaseDir, PROGRAM))
if (!readFileSync(path.join(files, PROGRAM)).includes('__TAURI_BUNDLE_TYPE_VAR_UNK')) {
  throw new Error('免安裝版的主程式被標成安裝版')
}
renameSync(path.join(releaseDir, 'bundle/nsis', names.setup), path.join(bundleDir, names.setup))

finishBundle({ key })

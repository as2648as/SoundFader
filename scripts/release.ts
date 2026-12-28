// 簽章並產生發布需要的檔案。安裝檔與免安裝版要先由 scripts/bundle.ts 建好。
// 用法：node scripts/release.ts --tag v0.1.0；加上 --check 時只核對標籤與 CHANGELOG.md，不需要安裝檔與私鑰。
// 私鑰取自環境變數 TAURI_SIGNING_PRIVATE_KEY；只在這一步使用，建置時不需要也不會讀取。
import { execFileSync } from 'node:child_process'
import { createHash, createPublicKey, verify } from 'node:crypto'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { targetDir } from './build-plugin.ts'
import { readVersion } from './version.ts'

const root = path.dirname(import.meta.dirname)

export const bundleDir = path.join(targetDir, 'bundle')
export const REPOSITORY = 'https://github.com/as2648as/SoundFader'
export const KEY = 'TAURI_SIGNING_PRIVATE_KEY'

export const fileNames = (version: string) => ({
  setup: `SoundFader_${version}_x64-setup.exe`,
  signature: `SoundFader_${version}_x64-setup.exe.sig`,
  portable: `SoundFader_${version}_x64-portable.zip`,
  manifest: 'latest.json',
  sums: 'SHA256SUMS',
  /** 發布頁的說明，不上傳。 */
  notes: 'release-notes.md',
})

export function checkTag(tag: string, version: string) {
  if (tag !== `v${version}`) throw new Error(`標籤 ${tag} 和 Cargo.toml 的版本 ${version} 不同`)
}

/** CHANGELOG.md 裡這個版本的內容；標題寫成 `## 0.1.0`。 */
export function changesOf(changelog: string, version: string): string | null {
  const sections = changelog.replaceAll('\r\n', '\n').split(/^## /m).slice(1)
  const section = sections.find((text) => text.split('\n')[0].trim() === version)
  return section?.split('\n').slice(1).join('\n').trim() || null
}

/**
 * 用公鑰核對 Tauri 的更新簽章 (minisign 格式)，並確認簽章寫明是這個版本。
 * 和使用者電腦上的檢查相同；簽錯金鑰的版本發布後，沒有人能更新。
 */
export function isSignedBy(publicKey: string, signature: string, content: Buffer, version: string): boolean {
  const lines = (text: string) => Buffer.from(text.trim(), 'base64').toString('utf8').split(/\r?\n/)
  const key = Buffer.from(lines(publicKey)[1], 'base64')
  const [, own, comment, whole] = lines(signature)
  const signed = Buffer.from(own, 'base64')
  const isValid = (data: Buffer, by: Buffer) => {
    const jwk = { kty: 'OKP', crv: 'Ed25519', x: key.subarray(10).toString('base64url') }
    return verify(null, data, createPublicKey({ key: jwk, format: 'jwk' }), by)
  }
  const trusted = comment.replace(/^trusted comment: /, '')
  return (
    signed.subarray(0, 2).toString() === 'ED' &&
    signed.subarray(2, 10).equals(key.subarray(2, 10)) &&
    isValid(createHash('blake2b512').update(content).digest(), signed.subarray(10)) &&
    isValid(Buffer.concat([signed.subarray(10), Buffer.from(trusted)]), Buffer.from(whole, 'base64')) &&
    trusted.split('\t').includes(`version:${version}`)
  )
}

export function updateManifest(version: string, notes: string, signature: string, date: Date) {
  const url = `${REPOSITORY}/releases/download/v${version}/${fileNames(version).setup}`
  return { version, notes, pub_date: date.toISOString(), platforms: { 'windows-x86_64': { signature, url } } }
}

const sha256 = (content: Buffer) => createHash('sha256').update(content).digest('hex')

export function releaseNotes(changes: string, files: [name: string, sha256: string][]): string {
  return `${changes}

## 下載

- \`${files[0][0]}\`：安裝檔，只裝給目前的使用者，不需要系統管理員權限。
- \`${files[1][0]}\`：免安裝版，解壓縮後執行 \`SoundFader.exe\`。

這些檔案沒有程式碼簽章，Windows 可能會顯示「Windows 已保護您的電腦」。先核對 SHA-256，相同再按「其他資訊 → 仍要執行」：

\`\`\`powershell
Get-FileHash .\\${files[0][0]}
\`\`\`

| 檔案 | SHA-256 |
|---|---|
${files.map(([name, hash]) => `| \`${name}\` | \`${hash}\` |`).join('\n')}
`
}

function sign(file: string, version: string, key: string) {
  execFileSync(
    process.execPath,
    [path.join(root, 'node_modules/@tauri-apps/cli/tauri.js'), 'signer', 'sign', '--app-version', version, file],
    { cwd: root, stdio: ['ignore', 'ignore', 'inherit'], env: { ...process.env, [KEY]: key } },
  )
}

const readChanges = (version: string) => changesOf(readFileSync(path.join(root, 'CHANGELOG.md'), 'utf8'), version)

/** 沒有私鑰時只產生 SHA256SUMS。`tag` 是要發布的版本，任何一項不對就停止。 */
export function finishBundle({ key, tag }: { key?: string; tag?: string }) {
  const version = readVersion()
  if (tag && !key) throw new Error(`沒有設定 ${KEY}`)
  const names = fileNames(version)
  const at = (name: string) => path.join(bundleDir, name)
  const changes = readChanges(version)

  const setup = readFileSync(at(names.setup))
  const listed = [names.setup, names.portable]
  if (key) {
    sign(at(names.setup), version, key)
    const signature = readFileSync(at(names.signature), 'utf8')
    const { pubkey } = JSON.parse(readFileSync(path.join(root, 'app/tauri.conf.json'), 'utf8')).plugins.updater
    if (!isSignedBy(pubkey, signature, setup, version)) {
      const problem = '簽章和 app/tauri.conf.json 的公鑰不符，使用者無法更新到這一版'
      if (tag) throw new Error(problem)
      console.warn(`注意：${problem}`)
    }
    const manifest = updateManifest(version, changes ?? '', signature, new Date())
    writeFileSync(at(names.manifest), `${JSON.stringify(manifest, null, 2)}\n`)
    listed.push(names.signature, names.manifest)
  } else {
    console.log(`沒有設定 ${KEY}，不產生更新用的 ${names.signature} 與 ${names.manifest}`)
  }
  const sums = listed.map((name): [string, string] => [name, sha256(readFileSync(at(name)))])
  writeFileSync(at(names.sums), sums.map(([name, hash]) => `${hash}  ${name}\n`).join(''))
  writeFileSync(at(names.notes), releaseNotes(changes ?? '', sums.slice(0, 2)))
  for (const name of [...listed, names.sums]) console.log(at(name))
}

if (import.meta.main) {
  const { tag, check } = parseArgs({ options: { tag: { type: 'string' }, check: { type: 'boolean' } } }).values
  if (!tag) throw new Error('請用 --tag 指定要發布的標籤，例如 v0.1.0')
  const version = readVersion()
  checkTag(tag, version)
  if (!readChanges(version)) throw new Error(`CHANGELOG.md 沒有 ${version} 的內容`)
  if (check) {
    console.log(`${tag} 可以發布`)
  } else {
    if (!existsSync(bundleDir)) throw new Error('還沒有安裝檔，請先執行 pnpm bundle')
    finishBundle({ key: process.env[KEY], tag })
  }
}

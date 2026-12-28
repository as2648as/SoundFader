import { execFileSync } from 'node:child_process'
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { expect, test } from 'vitest'
import { changesOf, checkTag, fileNames, finishBundle, isSignedBy, releaseNotes, updateManifest } from './release.ts'
import { renderNotices, type Shipped } from './third-party.ts'
import { parseVersion, readVersion } from './version.ts'

test('版本_取自 workspace，不是套件的版本', () => {
  const toml = '[dependencies]\nversion = "9.9.9"\n\n[workspace.package]\nversion = "0.2.0"\nedition = "2024"\n\n[profile.release]\n'
  expect(parseVersion(toml)).toBe('0.2.0')
  expect(() => parseVersion('[workspace.package]\nedition = "2024"\n\n[other]\nversion = "1.0.0"\n')).toThrow()
})

test('標籤和版本不同_不能發布', () => {
  expect(() => checkTag('v0.2.0', '0.2.0')).not.toThrow()
  for (const tag of ['0.2.0', 'v0.2.1', 'v0.2.0-beta']) expect(() => checkTag(tag, '0.2.0'), tag).toThrow()
})

test('更新內容_只取這個版本的一節', () => {
  const changelog = '# 更新內容\r\n\r\n說明\r\n\r\n## 0.2.0\r\n\r\n### 新功能\r\n\r\n- 新的\r\n\r\n## 0.1.0\r\n\r\n- 舊的\r\n'
  expect(changesOf(changelog, '0.2.0')).toBe('### 新功能\n\n- 新的')
  expect(changesOf(changelog, '0.2')).toBeNull()
  expect(changesOf('## 0.3.0\n\n## 0.2.0\n\n- 舊的\n', '0.3.0')).toBeNull()
})

test('發布說明_先列下載表格，分類用二級標題', () => {
  expect(releaseNotes('0.2.0', '### 新功能\n\n- 新的\n\n### 修正\n\n- 修好 ### 符號')).toBe(`## 下載

| 系統 | 安裝版 | 可攜版 |
|---|---|---|
| Windows 11 (x64) | [SoundFader_0.2.0_x64-setup.exe](https://github.com/as2648as/SoundFader/releases/download/v0.2.0/SoundFader_0.2.0_x64-setup.exe) | [SoundFader_0.2.0_x64-portable.zip](https://github.com/as2648as/SoundFader/releases/download/v0.2.0/SoundFader_0.2.0_x64-portable.zip) |

## 新功能

- 新的

## 修正

- 修好 ### 符號
`)
})

test('要上傳的檔案_簽章只在更新資訊裡，不另外附上', () => {
  const folder = mkdtempSync(path.join(tmpdir(), 'soundfader-release-'))
  try {
    const keyFile = path.join(folder, 'key')
    const tauri = path.join(import.meta.dirname, '../node_modules/@tauri-apps/cli/tauri.js')
    execFileSync(process.execPath, [tauri, 'signer', 'generate', '--ci', '-w', keyFile], { stdio: 'ignore' })
    const [key, publicKey] = [readFileSync(keyFile, 'utf8'), readFileSync(`${keyFile}.pub`, 'utf8')]
    for (const name of [keyFile, `${keyFile}.pub`]) rmSync(name)
    const version = readVersion()
    const { setup, portable } = fileNames(version)
    writeFileSync(path.join(folder, setup), '安裝檔')
    writeFileSync(path.join(folder, portable), '免安裝版')

    finishBundle({ key, folder })

    expect(readdirSync(folder).sort()).toEqual(['SHA256SUMS', portable, setup, 'latest.json', 'release-notes.md'].sort())
    const sums = readFileSync(path.join(folder, 'SHA256SUMS'), 'utf8')
    expect(sums.trim().split('\n').map((line) => line.split('  ')[1])).toEqual([setup, portable, 'latest.json'])
    const { signature } = JSON.parse(readFileSync(path.join(folder, 'latest.json'), 'utf8')).platforms['windows-x86_64']
    expect(isSignedBy(publicKey, signature, Buffer.from('安裝檔'), version)).toBe(true)
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
})

test('更新資訊_內容是純文字，下載網址指向這個標籤的安裝檔', () => {
  const manifest = updateManifest('0.2.0', '### 新功能\n\n- 新的\n\n### 修正\n\n- 修好的', 'c2ln', new Date('2026-12-28T00:00:00Z'))
  expect(manifest).toEqual({
    version: '0.2.0',
    notes: '新功能\n- 新的\n\n修正\n- 修好的',
    pub_date: '2026-12-28T00:00:00.000Z',
    platforms: {
      'windows-x86_64': {
        signature: 'c2ln',
        url: 'https://github.com/as2648as/SoundFader/releases/download/v0.2.0/SoundFader_0.2.0_x64-setup.exe',
      },
    },
  })
})

test('簽章_內容、版本或金鑰不同時不能發布', () => {
  // 由 tauri signer 以測試金鑰簽章，版本是 9.9.9
  const read = (name: string) => readFileSync(path.join(import.meta.dirname, '../app/tests/fixtures/update', name))
  const [key, signature, content] = [read('key.pub').toString(), read('package.sig').toString(), read('package.txt')]
  expect(isSignedBy(key, signature, content, '9.9.9')).toBe(true)
  expect(isSignedBy(key, signature, content, '9.9.8')).toBe(false)
  expect(isSignedBy(key, signature, Buffer.concat([content, Buffer.from('.')]), '9.9.9')).toBe(false)
  const { pubkey } = JSON.parse(readFileSync(path.join(import.meta.dirname, '../app/tauri.conf.json'), 'utf8')).plugins.updater
  expect(isSignedBy(pubkey, signature, content, '9.9.9')).toBe(false)
})

const shipped = (name: string, license: string, texts: string[], more: Partial<Shipped> = {}): Shipped => ({
  ...{ name, license, texts, version: '1.0.0', url: `https://example.com/${name}`, repository: null, authors: [] },
  ...more,
})

test('授權彙整_相同的條文只列一次，並列出原始碼位置', () => {
  const text = renderNotices([
    shipped('b', 'MPL-2.0', ['MPL 全文']),
    shipped('c', 'MIT', ['MIT 全文\r\n']),
    shipped('a', 'MIT', ['MIT 全文\n']),
  ])
  expect(text).toContain('b 1.0.0\n  MPL-2.0\n  https://example.com/b')
  expect(text).toContain('a 1.0.0, c 1.0.0\n')
  expect(text.split('MIT 全文')).toHaveLength(2)
  expect(text).toContain('MPL 全文')
})

test('套件沒有附授權檔_沿用同一個 repo 的，其次是 MIT 條文，都沒有時不能產生', () => {
  const repository = 'https://example.com/repo'
  const sibling = renderNotices([
    shipped('a', 'BSD-3-Clause', ['BSD 全文'], { repository }),
    shipped('b', 'BSD-3-Clause', [], { repository }),
  ])
  expect(sibling).toContain('a 1.0.0, b 1.0.0\n')
  expect(renderNotices([shipped('a', 'Apache-2.0 OR MIT', [], { authors: ['某人'] })])).toContain('Copyright (c) 某人')
  expect(() => renderNotices([shipped('a', 'BSD-3-Clause', [])])).toThrow('a 1.0.0')
})

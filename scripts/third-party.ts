// 把成品用到的 Rust 與 pnpm 套件授權彙整成一個檔案，內容都來自已安裝的套件。
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { build, type Rolldown } from 'vite'

const root = path.dirname(import.meta.dirname)

/** 放進安裝檔的執行檔。 */
const PROGRAMS = ['soundfader', 'sf-mcp', 'sf-plugin-matrix', 'sf-plugin-windows']
const TARGET = 'x86_64-pc-windows-msvc'

/** 和 NuGet 套件 build/native/x64/WebView2LoaderStatic.lib 相同。 */
const WEBVIEW_LOADER = {
  version: '1.0.3800.47',
  sha256: '89c6b872783b8f6c3cedbff618adb42082d455c615453ae10cfc753f1e8f25d8',
}

export interface Shipped {
  name: string
  version: string
  license: string
  /** 原始碼在哪裡。 */
  url: string
  repository: string | null
  authors: string[]
  /** 套件附的授權檔。 */
  texts: string[]
}

/** 有些套件沒有附授權檔；條文相同，只差著作權人。 */
const mit = (holder: string) => `MIT License

Copyright (c) ${holder}

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`

function textsOf(own: Shipped, all: Shipped[]): string[] {
  if (own.texts.length > 0) return own.texts
  // 同一個 repo 的套件共用一份授權
  const sibling = all.find(
    ({ repository, license, texts }) =>
      repository !== null && repository === own.repository && license === own.license && texts.length > 0,
  )
  if (sibling) return sibling.texts
  if (own.license.split(/[\s/()]+/).includes('MIT')) return [mit(own.authors.join(', ') || `${own.name} contributors`)]
  throw new Error(`${own.name} ${own.version} (${own.license}) 沒有附授權檔`)
}

/** 條文相同的套件只列一次。 */
export function renderNotices(packages: Shipped[]): string {
  const sorted = packages.toSorted((a, b) => a.name.localeCompare(b.name, 'en') || a.version.localeCompare(b.version, 'en'))
  const users = new Map<string, string[]>()
  for (const own of sorted) {
    for (const text of textsOf(own, packages)) {
      const clean = text.replaceAll('\r\n', '\n').replace(/[ \t]+$/gm, '').trim()
      users.set(clean, [...(users.get(clean) ?? []), `${own.name} ${own.version}`])
    }
  }
  const list = sorted.map(({ name, version, license, url }) => `${name} ${version}\n  ${license}\n  ${url}`)
  const line = '='.repeat(80)
  const texts = [...users].map(([text, names]) => `${line}\n${names.join(', ')}\n${line}\n\n${text}`)
  return `SoundFader 使用下列套件，沒有修改它們的內容；網址是套件的位置，以 MPL-2.0 授權的套件可以從那裡取得原始碼。
SoundFader includes the following unmodified packages. Each link leads to the package, where the source code of packages under MPL-2.0 is available.

${list.join('\n\n')}

${texts.join('\n\n')}
`
}

function licenseFiles(folder: string): string[] {
  return readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(entry.name))
    .map((entry) => readFileSync(path.join(folder, entry.name), 'utf8'))
}

interface CargoPackage {
  name: string
  version: string
  license: string | null
  repository: string | null
  authors: string[]
  source: string | null
  manifest_path: string
}

/**
 * webview2-com-sys 附的 WebView2 載入程式會連結進主程式，但套件沒有附 Microsoft 的授權。
 * 條文抄自同一版 NuGet 套件的 LICENSE.txt；載入程式改變時停止，要重新核對版本與條文。
 */
function webviewLoader(folder: string): Shipped {
  const library = readFileSync(path.join(folder, 'x64/WebView2LoaderStatic.lib'))
  if (createHash('sha256').update(library).digest('hex') !== WEBVIEW_LOADER.sha256) {
    throw new Error('WebView2 載入程式的版本改變了，要更新 WEBVIEW_LOADER 與 scripts/licenses/webview2-loader.txt')
  }
  const { version } = WEBVIEW_LOADER
  return {
    name: 'Microsoft.Web.WebView2 (WebView2Loader)',
    version,
    license: 'BSD-3-Clause',
    url: `https://www.nuget.org/packages/Microsoft.Web.WebView2/${version}`,
    repository: null,
    authors: ['Microsoft'],
    texts: [readFileSync(path.join(import.meta.dirname, 'licenses/webview2-loader.txt'), 'utf8')],
  }
}

/** 只算連結進執行檔的套件，不含只在建置時使用的。 */
function rustPackages(): Shipped[] {
  const cargo = (...args: string[]) =>
    execFileSync('cargo', args, { cwd: root, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 })
  const tree = cargo(
    ...['tree', '--locked', '--target', TARGET, '--edges', 'normal,no-proc-macro'],
    ...['--prefix', 'none', '--no-dedupe', '--format', '{p}'],
    ...PROGRAMS.flatMap((name) => ['--package', name]),
  )
  const linked = new Set(tree.split(/\r?\n/).map((line) => line.split(' ').slice(0, 2).join(' ')))
  const { packages }: { packages: CargoPackage[] } = JSON.parse(
    cargo('metadata', '--format-version', '1', '--locked', '--filter-platform', TARGET),
  )
  const used = packages.filter(({ name, version, source }) => source !== null && linked.has(`${name} v${version}`))
  const webview = used.find(({ name }) => name === 'webview2-com-sys')
  if (!webview) throw new Error('找不到 webview2-com-sys')
  const shipped = used.map(({ name, version, license, repository, authors, manifest_path }) => ({
    name,
    version,
    license: license ?? '',
    url: `https://crates.io/crates/${name}/${version}`,
    repository,
    authors,
    texts: licenseFiles(path.dirname(manifest_path)),
  }))
  return [...shipped, webviewLoader(path.dirname(webview.manifest_path))]
}

/** 實際打包進介面的套件。 */
async function uiPackages(): Promise<Shipped[]> {
  const { output } = (await build({
    configFile: path.join(root, 'vite.config.ts'),
    logLevel: 'warn',
    build: { write: false },
  })) as Rolldown.RolldownOutput
  const folders = new Set<string>()
  for (const file of output) {
    for (const id of file.type === 'chunk' ? file.moduleIds : []) {
      const folder = /^.*[\\/]node_modules[\\/](?:@[^\\/]+[\\/])?[^\\/]+/.exec(id.replace(/^\0/, ''))?.[0]
      if (folder) folders.add(folder)
    }
  }
  return [...folders].map((folder) => {
    const manifest = JSON.parse(readFileSync(path.join(folder, 'package.json'), 'utf8'))
    const { name, version, license, author } = manifest
    return {
      name,
      version,
      license,
      url: `https://www.npmjs.com/package/${name}/v/${version}`,
      repository: manifest.repository?.url ?? manifest.repository ?? null,
      authors: author ? [typeof author === 'string' ? author : author.name] : [],
      texts: licenseFiles(folder),
    }
  })
}

export async function thirdPartyNotices(): Promise<string> {
  const packages = [...rustPackages(), ...(await uiPackages())]
  const apache = packages.flatMap(({ texts }) => texts).find((text) => /^\s*Apache License\s+Version 2\.0/.test(text))
  if (!apache) throw new Error('找不到 Apache-2.0 的條文')
  // 圖示直接抄進 ui/components/base/icons.ts，不是安裝的套件
  packages.push({
    name: 'Material Design Icons',
    version: '(icons)',
    license: 'Apache-2.0',
    url: 'https://github.com/Templarian/MaterialDesign',
    repository: null,
    authors: [],
    texts: [apache],
  })
  return renderNotices(packages)
}

if (import.meta.main) console.log(await thirdPartyNotices())

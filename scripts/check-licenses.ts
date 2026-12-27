// 授權檢查：涵蓋 Rust 與 pnpm 的直接與間接依賴。
import { execSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import path from 'node:path'

export interface Package {
  source: 'Rust' | 'pnpm'
  name: string
  version: string
  license: string | null
  direct: boolean
}

export interface LicenseException {
  source: Package['source']
  name: string
  license: string
  reason: string
}

/** 直接使用的套件只能是這兩種授權。 */
const DIRECT_LICENSES = new Set(['MIT', 'Apache-2.0'])

/** 間接依賴另外接受的寬鬆授權。有附帶義務的授權不能加在這裡，要逐一列入 EXCEPTIONS。 */
const INDIRECT_LICENSES = new Set([
  ...DIRECT_LICENSES,
  'Apache-2.0 WITH LLVM-exception',
  'BSD-2-Clause',
  'BSD-3-Clause',
  'BSL-1.0',
  'CC0-1.0',
  'ISC',
  'Unicode-3.0',
  'Zlib',
])

/** 個別例外：只對指定套件的指定授權有效，不再用到時必須移除。 */
const EXCEPTIONS: LicenseException[] = [
  { source: 'Rust', name: 'option-ext', license: 'MPL-2.0', reason: '使用者已接受：由 tauri 經 dirs 帶入，會放進成品，安裝檔要附上它的授權與原始碼連結' },
  { source: 'Rust', name: 'cssparser', license: 'MPL-2.0', reason: '使用者已接受：由 tauri-build、tauri-codegen 經 dom_query 帶入，只在建置時使用' },
  { source: 'Rust', name: 'cssparser-macros', license: 'MPL-2.0', reason: '使用者已接受：由 tauri-build、tauri-codegen 經 dom_query 帶入，只在建置時使用' },
  { source: 'Rust', name: 'dtoa-short', license: 'MPL-2.0', reason: '使用者已接受：由 tauri-build、tauri-codegen 經 dom_query 帶入，只在建置時使用' },
  { source: 'Rust', name: 'selectors', license: 'MPL-2.0', reason: '使用者已接受：由 tauri-build、tauri-codegen 經 dom_query 帶入，只在建置時使用' },
  { source: 'pnpm', name: 'lightningcss', license: 'MPL-2.0', reason: '使用者已接受：由 vite 帶入，只在建置介面時使用' },
  { source: 'pnpm', name: 'lightningcss-win32-x64-msvc', license: 'MPL-2.0', reason: '使用者已接受：由 vite 帶入，只在建置介面時使用' },
]

/** 判斷 SPDX 授權條件能否只靠允許的授權滿足；無法解讀時視為不允許。 */
export function isLicenseAllowed(expression: string, allowed: ReadonlySet<string>): boolean {
  // 舊式 crate 用斜線表示「擇一」
  const tokens = expression.replaceAll('/', ' OR ').match(/[()]|[^\s()]+/g) ?? []
  let position = 0

  function parseOr(): boolean {
    let result = parseAnd()
    while (tokens[position] === 'OR') {
      position++
      const right = parseAnd()
      result ||= right
    }
    return result
  }

  function parseAnd(): boolean {
    let result = parseLicense()
    while (tokens[position] === 'AND') {
      position++
      const right = parseLicense()
      result &&= right
    }
    return result
  }

  function parseLicense(): boolean {
    if (tokens[position] === '(') {
      position++
      const result = parseOr()
      return tokens[position++] === ')' && result
    }
    let license = tokens[position++]
    if (tokens[position] === 'WITH') {
      license += ` WITH ${tokens[position + 1]}`
      position += 2
    }
    return license !== undefined && allowed.has(license)
  }

  return parseOr() && position === tokens.length
}

export function findLicenseProblems(
  packages: Package[],
  indirectLicenses: ReadonlySet<string>,
  exceptions: LicenseException[],
): string[] {
  const problems: string[] = []
  const unused = new Set(exceptions)

  for (const { source, name, version, license, direct } of packages) {
    if (license && isLicenseAllowed(license, direct ? DIRECT_LICENSES : indirectLicenses)) continue
    const exception = exceptions.find((e) => e.source === source && e.name === name && e.license === license)
    if (exception) {
      unused.delete(exception)
    } else {
      problems.push(`${source} ${name} ${version}：${license ?? '授權不明'} (${direct ? '直接使用' : '間接依賴'})`)
    }
  }

  for (const { source, name, license } of unused) {
    problems.push(`${source} ${name}：例外 (${license}) 已經用不到，請移除`)
  }
  return problems
}

function run(command: string, cwd: string) {
  return JSON.parse(execSync(command, { cwd, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 }))
}

interface CargoMetadata {
  packages: { id: string; name: string; version: string; license: string | null }[]
  workspace_members: string[]
  resolve: { nodes: { id: string; dependencies: string[] }[] }
}

/** 包含所有作業系統的依賴，比實際編進 Windows 版的多。 */
function readRustPackages(root: string): Package[] {
  const metadata: CargoMetadata = run('cargo metadata --format-version 1 --locked', root)
  const members = new Set(metadata.workspace_members)
  const direct = new Set(
    metadata.resolve.nodes.filter((node) => members.has(node.id)).flatMap((node) => node.dependencies),
  )
  return metadata.packages
    .filter(({ id }) => !members.has(id))
    .map(({ id, name, version, license }) => ({ source: 'Rust', name, version, license, direct: direct.has(id) }))
}

/** 包含目前平台安裝的所有依賴；其他平台專用的套件不會安裝，因此不在內。 */
function readPnpmPackages(root: string): Package[] {
  const manifest = JSON.parse(readFileSync(path.join(root, 'package.json'), 'utf8'))
  const direct = new Set(Object.keys({ ...manifest.dependencies, ...manifest.devDependencies }))
  const groups: Record<string, { name: string; versions: string[] }[]> = run('pnpm licenses list --json', root)
  return Object.entries(groups).flatMap(([license, packages]) =>
    packages.flatMap(({ name, versions }) =>
      versions.map((version): Package => ({
        source: 'pnpm',
        name,
        version,
        license: license === 'Unknown' ? null : license,
        direct: direct.has(name),
      })),
    ),
  )
}

function main() {
  const root = path.dirname(import.meta.dirname)
  const rust = readRustPackages(root)
  const pnpm = readPnpmPackages(root)
  const problems = findLicenseProblems([...rust, ...pnpm], INDIRECT_LICENSES, EXCEPTIONS)

  for (const { source, name, license, reason } of EXCEPTIONS) {
    console.log(`例外：${source} ${name} (${license})，${reason}`)
  }
  if (problems.length > 0) {
    console.error(`授權不符合規則：\n  ${problems.join('\n  ')}`)
    process.exitCode = 1
  } else {
    console.log(`授權檢查通過 (Rust ${rust.length} 個、pnpm ${pnpm.length} 個)`)
  }
}

if (import.meta.main) main()

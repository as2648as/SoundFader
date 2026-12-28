// 版本只寫在 Cargo.toml 的 [workspace.package]；其他地方都從這裡取得。
import { readFileSync } from 'node:fs'
import path from 'node:path'

export function parseVersion(cargoToml: string): string {
  const section = cargoToml.split(/^\[workspace\.package\]$/m)[1]?.split(/^\[/m)[0]
  const version = section && /^version = "([^"]+)"$/m.exec(section)?.[1]
  if (!version) throw new Error('Cargo.toml 的 [workspace.package] 沒有 version')
  return version
}

export const readVersion = () =>
  parseVersion(readFileSync(path.join(import.meta.dirname, '../Cargo.toml'), 'utf8').replaceAll('\r\n', '\n'))

import { convertFileSrc } from '@tauri-apps/api/core'
import type { ImportModule } from './modules.svelte.ts'

/** 主程式只提供啟用中的插件，見 app/src/modules.rs。 */
export const importModule: ImportModule = (plugin, ability, load) =>
  import(/* @vite-ignore */ `${convertFileSrc('', 'plugin')}${plugin}/${ability}/${load}`)

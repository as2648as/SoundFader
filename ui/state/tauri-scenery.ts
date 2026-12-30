import { invoke } from '@tauri-apps/api/core'
import type { Screen, ScenerySource } from './scenery.svelte.ts'

/** 格式見 app/src/backdrop/effect.rs：寬、高 (u32，little-endian)，接著是 RGBA。 */
async function frame(command: string, params: Record<string, number>): Promise<ImageData> {
  const buffer = await invoke<ArrayBuffer>(command, params)
  const size = new DataView(buffer)
  return new ImageData(new Uint8ClampedArray(buffer, 8), size.getUint32(0, true), size.getUint32(4, true))
}

export const tauriScenery: ScenerySource = {
  async screens() {
    const found = await invoke<{ screens: Screen[]; hasWallpaper: boolean; origin: [number, number] }>(
      'wallpaper_screens',
    )
    return { ...found, origin: { x: found.origin[0], y: found.origin[1] } }
  },
  wallpaper: (screen, { blur, saturation, dim }) => frame('wallpaper_frame', { screen, blur, saturation, dim }),
  image: ({ blur, saturation, dim }) => frame('image_frame', { blur, saturation, dim }),
}

/** 假的桌布與圖片：左上、右上、左下、右下四種顏色，看得出位置與裁切。 */
import type { ScenerySource } from '../scenery.svelte.ts'

const COLORS = [
  [190, 70, 60],
  [60, 120, 190],
  [70, 160, 90],
  [180, 150, 60],
]

/** 和 tokens.css 的 --bg 相同。 */
const BASE = [13, 16, 23]

function picture(width: number, height: number, dim: number): ImageData {
  const image = new ImageData(width, height)
  for (let i = 0; i < width * height; i++) {
    const color = COLORS[(i % width < width / 2 ? 0 : 1) + (i < (width * height) / 2 ? 0 : 2)]
    for (let c = 0; c < 3; c++) image.data[i * 4 + c] = (color[c] * (100 - dim) + BASE[c] * dim) / 100
    image.data[i * 4 + 3] = 255
  }
  return image
}

export class FakeScenery implements ScenerySource {
  hasWallpaper = true

  async screens() {
    return {
      screens: [{ x: 0, y: 0, width: 1920, height: 1080 }],
      hasWallpaper: this.hasWallpaper,
      origin: { x: 100, y: 80 },
    }
  }

  wallpaper = async (_screen: number, { dim }: { dim: number }) => picture(192, 108, dim)

  image = async ({ dim }: { dim: number }) => picture(300, 200, dim)
}

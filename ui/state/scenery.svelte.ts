import { baseDim } from '../layout/backdrop.ts'
import type { Look } from './api.ts'

/** 一個螢幕在桌面上的範圍，單位是實際像素。 */
export interface Screen {
  x: number
  y: number
  width: number
  height: number
}

export interface Point {
  x: number
  y: number
}

/** 圖片由主程式算好；預覽與測試用假的圖。 */
export interface ScenerySource {
  screens(): Promise<{ screens: Screen[]; hasWallpaper: boolean; origin: Point }>
  /** 調整後的桌布；`blur` 是實際像素。 */
  wallpaper(screen: number, look: Look): Promise<ImageData>
  /** 使用者的圖片，參數的單位和設定相同。 */
  image(look: Look): Promise<ImageData>
}

/** 一次只算一張，拖動滑桿時略過中間的值，只算最新的。 */
class Latest {
  #next: (() => Promise<void>) | null = null
  #running: Promise<void> | null = null

  run(work: () => Promise<void>): Promise<void> {
    this.#next = work
    this.#running ??= this.#drain()
    return this.#running
  }

  async #drain() {
    try {
      while (this.#next) {
        const work = this.#next
        this.#next = null
        await work()
      }
    } catch (error) {
      console.warn('無法讀取背景', error)
    } finally {
      this.#running = null
    }
  }
}

interface Pane extends Screen {
  canvas: HTMLCanvasElement
  /** 還沒算，或設定已經改變。 */
  stale: boolean
}

function paint(canvas: HTMLCanvasElement, frame: ImageData) {
  canvas.width = frame.width
  canvas.height = frame.height
  canvas.getContext('2d')!.putImageData(frame, 0, 0)
}

/** 視窗背景的圖：Mica 用的桌布，以及使用者的圖片。 */
export class Scenery {
  /** 視窗內容左上角在桌面上的位置，單位是實際像素。 */
  origin = $state.raw<Point>({ x: 0, y: 0 })
  panes = $state.raw<Pane[]>([])
  hasWallpaper = $state(true)
  /** 每次重畫都是新的物件，預覽才知道要跟著更新。 */
  image = $state.raw<{ canvas: HTMLCanvasElement } | null>(null)
  #source: ScenerySource
  #wallpaperWork = new Latest()
  #imageWork = new Latest()
  #look: Look = { blur: 0, dim: 0, saturation: 100 }

  constructor(source: ScenerySource) {
    this.#source = source
  }

  /** 重新讀取桌布並調整。換桌布、換螢幕與調整都用這個。 */
  showWallpaper(look: Look): Promise<void> {
    this.#look = { ...look, dim: baseDim(look.dim) }
    return this.#wallpaperWork.run(async () => {
      const { screens, hasWallpaper, origin } = await this.#source.screens()
      this.hasWallpaper = hasWallpaper
      this.origin = origin
      const same = JSON.stringify(screens) === JSON.stringify(this.panes.map(({ x, y, width, height }) => ({ x, y, width, height })))
      if (same) for (const pane of this.panes) pane.stale = true
      else this.panes = screens.map((screen) => ({ ...screen, canvas: document.createElement('canvas'), stale: true }))
      await this.#drawPanes()
    })
  }

  /** 只算視窗碰得到的螢幕，其他的等視窗移過去才算。 */
  async #drawPanes() {
    for (const [index, pane] of this.panes.entries()) {
      if (!pane.stale || !this.#touches(pane)) continue
      const frame = await this.#source.wallpaper(index, { ...this.#look, blur: this.#look.blur * devicePixelRatio })
      pane.stale = false
      paint(pane.canvas, frame)
    }
  }

  #touches({ x, y, width, height }: Screen) {
    const right = this.origin.x + innerWidth * devicePixelRatio
    const bottom = this.origin.y + innerHeight * devicePixelRatio
    return this.origin.x < x + width && right > x && this.origin.y < y + height && bottom > y
  }

  /** 視窗移動或縮放。 */
  moved(origin: Point = this.origin) {
    this.origin = origin
    if (this.panes.some((pane) => pane.stale && this.#touches(pane))) {
      void this.#wallpaperWork.run(() => this.#drawPanes())
    }
  }

  showImage(look: Look): Promise<void> {
    return this.#imageWork.run(async () => {
      const frame = await this.#source.image({ ...look, dim: baseDim(look.dim) })
      const canvas = this.image?.canvas ?? document.createElement('canvas')
      paint(canvas, frame)
      this.image = { canvas }
    })
  }
}

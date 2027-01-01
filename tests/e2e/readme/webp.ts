/**
 * 把一張張畫面合成會動的 WebP。每一格由瀏覽器壓縮，這裡只依 WebP 的容器格式組起來，不需要另外的套件。
 * 格式見 https://developers.google.com/speed/webp/docs/riff_container
 */
import type { Browser, Page } from '@playwright/test'

/** 一次比對與更新的格子，和 VP8 的巨集區塊一樣大，壓縮的誤差才不會跑到沒更新的地方。 */
const BLOCK = 16

interface Patch {
  x: number
  y: number
  width: number
  height: number
  /** 這一格的內容，base64。 */
  color: string
  /** 哪些格子要更新；null 是整張。 */
  mask: string | null
}

/** 一個區塊：四個字的名稱、長度與內容，長度是奇數時補一個 0。 */
function chunk(name: string, body: Buffer): Buffer {
  const head = Buffer.alloc(8)
  head.write(name, 'latin1')
  head.writeUInt32LE(body.length, 4)
  return Buffer.concat([head, body, Buffer.alloc(body.length % 2)])
}

/** 從瀏覽器壓好的檔案裡取出一個區塊的內容。 */
function pick(file: Buffer, name: string): Buffer {
  for (let at = 12; at < file.length; ) {
    const size = file.readUInt32LE(at + 4)
    if (file.toString('latin1', at, at + 4) === name) return file.subarray(at + 8, at + 8 + size)
    at += 8 + size + (size % 2)
  }
  throw new Error(`瀏覽器壓縮的 WebP 沒有 ${name}`)
}

function uint24(...values: number[]): Buffer {
  const body = Buffer.alloc(values.length * 3)
  values.forEach((value, index) => body.writeUIntLE(value, index * 3, 3))
  return body
}

export class Encoder {
  readonly #page: Page
  readonly #size: { width: number; height: number }
  readonly #quality: number
  readonly #frames: { patch: Patch; ms: number }[] = []

  private constructor(page: Page, size: { width: number; height: number }, quality: number) {
    this.#page = page
    this.#size = size
    this.#quality = quality
  }

  static async open(browser: Browser, size: { width: number; height: number }, quality: number) {
    return new Encoder(await browser.newPage(), size, quality)
  }

  /** 加上一格；和上一格相同時只延長時間。 */
  async add(png: Buffer, ms: number) {
    const patch = await this.#page.evaluate(comparePatch, { png: png.toString('base64'), block: BLOCK, quality: this.#quality })
    const last = this.#frames.at(-1)
    if (patch) this.#frames.push({ patch, ms })
    else if (last) last.ms += ms
  }

  /** 只有一格時也可以用，會是一般的 WebP 動畫。 */
  async finish(): Promise<Buffer> {
    await this.#page.close()
    const { width, height } = this.#size
    const frames = this.#frames.map(({ patch, ms }) => {
      const place = uint24(patch.x / 2, patch.y / 2, patch.width - 1, patch.height - 1, ms)
      const color = chunk('VP8 ', pick(Buffer.from(patch.color, 'base64'), 'VP8 '))
      const alpha = patch.mask === null ? [] : [chunk('ALPH', pick(Buffer.from(patch.mask, 'base64'), 'ALPH'))]
      // 0：疊在上一格上面，結束後保留
      return chunk('ANMF', Buffer.concat([place, Buffer.from([0]), ...alpha, color]))
    })
    // 0x12：會動，而且有透明的部分
    const header = chunk('VP8X', Buffer.concat([Buffer.from([0x12, 0, 0, 0]), uint24(width - 1, height - 1)]))
    // 底色 4 bytes，重複次數 0 是一直重複
    const body = Buffer.concat([Buffer.from('WEBP', 'latin1'), header, chunk('ANIM', Buffer.alloc(6)), ...frames])
    return chunk('RIFF', body)
  }
}

/** 把一張截圖壓成靜態的 WebP。 */
export async function toWebp(browser: Browser, png: Buffer, quality: number): Promise<Buffer> {
  const page = await browser.newPage()
  const patch = await page.evaluate(comparePatch, { png: png.toString('base64'), block: BLOCK, quality })
  await page.close()
  return Buffer.from(patch!.color, 'base64')
}

/** 在頁面裡執行：找出和已經畫上去的內容不同的格子，只壓縮那一塊。 */
async function comparePatch({ png, block, quality }: { png: string; block: number; quality: number }): Promise<Patch | null> {
  /** 差距這麼小時看不出來。 */
  const SAME = 3
  const kept = globalThis as unknown as { shown?: Uint32Array; canvas?: OffscreenCanvas }
  const bytes = Uint8Array.from(atob(png), (letter) => letter.charCodeAt(0))
  const image = await createImageBitmap(new Blob([bytes], { type: 'image/png' }))
  const { width, height } = image
  const canvas = new OffscreenCanvas(width, height)
  const paint = canvas.getContext('2d', { alpha: false, willReadFrequently: true })!
  paint.drawImage(image, 0, 0)

  const encode = async (from: OffscreenCanvas) => {
    const file = new Uint8Array(await (await from.convertToBlob({ type: 'image/webp', quality })).arrayBuffer())
    let text = ''
    for (let at = 0; at < file.length; at += 0x8000) text += String.fromCharCode(...file.subarray(at, at + 0x8000))
    return btoa(text)
  }

  const now = new Uint32Array(paint.getImageData(0, 0, width, height).data.buffer)
  const before = kept.shown
  kept.shown = now
  if (!before) return { x: 0, y: 0, width, height, color: await encode(canvas), mask: null }

  const differs = (a: number, b: number) =>
    a !== b && [0, 8, 16].some((shift) => Math.abs(((a >> shift) & 255) - ((b >> shift) & 255)) > SAME)
  const [columns, rows] = [Math.ceil(width / block), Math.ceil(height / block)]
  const changed = new Set<number>()
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      const [right, bottom] = [Math.min(width, (column + 1) * block), Math.min(height, (row + 1) * block)]
      search: for (let y = row * block; y < bottom; y++) {
        for (let x = column * block; x < right; x++) {
          if (!differs(now[y * width + x], before[y * width + x])) continue
          changed.add(row * columns + column)
          break search
        }
      }
      // 沒有更新的格子維持原本畫上去的，下次才會和它比，小的變化不會一直累積
      if (!changed.has(row * columns + column)) {
        for (let y = row * block; y < bottom; y++) now.set(before.subarray(y * width + column * block, y * width + right), y * width + column * block)
      }
    }
  }
  if (changed.size === 0) return null

  const cells = [...changed].map((index) => [index % columns, Math.floor(index / columns)])
  const [left, top] = [0, 1].map((axis) => Math.min(...cells.map((cell) => cell[axis])) * block)
  const right = Math.min(width, (Math.max(...cells.map(([column]) => column)) + 1) * block)
  const bottom = Math.min(height, (Math.max(...cells.map(([, row]) => row)) + 1) * block)
  const size = [right - left, bottom - top] as const
  const color = new OffscreenCanvas(...size)
  const mask = new OffscreenCanvas(...size)
  const colorPaint = color.getContext('2d', { alpha: false })!
  const maskPaint = mask.getContext('2d')!
  colorPaint.fillStyle = '#1b1838'
  colorPaint.fillRect(0, 0, ...size)
  // 旁邊的格子也放真的內容但不顯示，壓縮時的邊緣平滑才不會混到填充的顏色
  for (const [column, row] of cells) {
    const [x, y, side] = [(column - 1) * block - left, (row - 1) * block - top, block * 3]
    colorPaint.save()
    colorPaint.beginPath()
    colorPaint.rect(x, y, side, side)
    colorPaint.clip()
    colorPaint.drawImage(canvas, -left, -top)
    colorPaint.restore()
    maskPaint.fillRect(column * block - left, row * block - top, block, block)
  }
  const isWhole = changed.size === Math.ceil(size[0] / block) * Math.ceil(size[1] / block)
  return { x: left, y: top, width: size[0], height: size[1], color: await encode(color), mask: isWhole ? null : await encode(mask) }
}

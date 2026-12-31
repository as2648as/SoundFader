/** 背景圖片在視窗裡的擺法。 */
interface Size {
  width: number
  height: number
}

export interface ImageLook {
  fit: 'fill' | 'contain'
  /** 100 是剛好填滿或完整顯示。 */
  zoom: number
  /** 圖片與視窗對齊的位置，0 到 100；0 是左邊或上方對齊。 */
  x: number
  y: number
}

const scaleOf = (view: Size, image: Size, { fit, zoom }: ImageLook) => {
  const pick = fit === 'fill' ? Math.max : Math.min
  return (pick(view.width / image.width, view.height / image.height) * zoom) / 100
}

/**
 * 視窗的底要混入多少底色，百分比。外框、清單與設定頁的左側欄直接畫在它上面，
 * 所以最多只透出一半，壓暗調到最低時文字仍看得見。
 */
export const baseDim = (dim: number) => (100 + dim) / 2

/** 圖片左上角的位置與縮放倍率。 */
export function placeImage(view: Size, image: Size, look: ImageLook) {
  const scale = scaleOf(view, image, look)
  return {
    left: ((view.width - image.width * scale) * look.x) / 100,
    top: ((view.height - image.height * scale) * look.y) / 100,
    scale,
  }
}

/** 把圖片移動 (dx, dy) 之後的對齊位置。圖片和視窗一樣大的方向沒有可以移動的空間。 */
export function moveImage(view: Size, image: Size, look: ImageLook, dx: number, dy: number) {
  const scale = scaleOf(view, image, look)
  const move = (position: number, distance: number, space: number) =>
    Math.abs(space) < 1 ? position : Math.min(100, Math.max(0, position + (distance / space) * 100))
  return {
    x: move(look.x, dx, view.width - image.width * scale),
    y: move(look.y, dy, view.height - image.height * scale),
  }
}

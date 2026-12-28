/** 自由網格的排列計算，單位是格；和群組的內容、像素與存檔無關。 */

export const COLUMNS = 12

export interface Cells {
  x: number
  y: number
  w: number
  h: number
}

/** 一個排好的群組。 */
export interface Piece {
  id: string
  /** 使用者調整後的位置，以及當時看到的大小。 */
  at: Cells
  /** 目前的大小；展開、折疊、換方向或內容改變後，會和當時不同。 */
  size: Pick<Cells, 'w' | 'h'>
}

export type Placed = Map<string, Cells>

export const overlaps = (a: Cells, b: Cells) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h

const byPlace = (a: Cells, b: Cells) => a.y - b.y || a.x - b.x

/** 存的內容可能缺少大小，所以也接受 null。 */
export const isSame = (a: Record<keyof Cells, number | null>, b: Cells) => a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h

/** 由上往下、由左往右找第一個放得下的空位。 */
export function firstFit(taken: readonly Cells[], { w, h }: Pick<Cells, 'w' | 'h'>): Cells {
  for (let y = 0; ; y++) {
    for (let x = 0; x + w <= COLUMNS; x++) {
      const spot = { x, y, w, h }
      if (!taken.some((other) => overlaps(spot, other))) return spot
    }
  }
}

/** 使用者調整後的排列換成目前的大小：變小時緊貼的靠回來，變大時推開擋到的，其他的不動。 */
export function settle(pieces: readonly Piece[]): Placed {
  const items = [...pieces]
    .sort((a, b) => byPlace(a.at, b.at))
    .map(({ id, at, size }) => ({ id, at, size, now: { ...at, w: Math.min(at.w, size.w), h: Math.min(at.h, size.h) } }))
  pull(items, 'x', 'w', 'y', 'h')
  pull(items, 'y', 'h', 'x', 'w')
  const all = items.map(({ now }) => now)
  for (const { now, size } of items) if (size.w > now.w || size.h > now.h) grow(now, size, all)
  return new Map(items.map(({ id, now }) => [id, now]))
}

/** 原本緊貼左邊 (或上面) 的群組，跟著靠過去，途中被擋住就停下。 */
function pull(
  items: readonly { at: Cells; now: Cells }[],
  start: 'x' | 'y',
  length: 'w' | 'h',
  side: 'x' | 'y',
  breadth: 'w' | 'h',
) {
  const faces = (a: Cells, b: Cells) => a[side] < b[side] + b[breadth] && b[side] < a[side] + a[breadth]
  const end = (cells: Cells) => cells[start] + cells[length]
  for (const { at, now } of [...items].sort((a, b) => a.at[start] - b.at[start])) {
    const touching = items.filter((other) => end(other.at) === at[start] && faces(other.at, at))
    if (touching.length === 0) continue
    const inWay = items.filter((other) => end(other.now) <= now[start] && faces(other.now, now))
    now[start] = Math.min(now[start], Math.max(...[...touching, ...inWay].map((other) => end(other.now))))
  }
}

/** 變大的留在原位；原本在右邊的往右讓，放不下的和原本在下面的往下讓。 */
function grow(one: Cells, size: Pick<Cells, 'w' | 'h'>, all: readonly Cells[]) {
  const was = { ...one }
  Object.assign(one, size, { x: Math.min(one.x, COLUMNS - size.w) })
  // 右邊的空間不夠而往左移時，不擠走左邊的，自己往下
  for (;;) {
    const blocking = all.filter(
      (other) => other !== one && overlaps(one, other) && other.x < was.x + was.w && other.y < was.y + was.h,
    )
    if (blocking.length === 0) break
    one.y = Math.max(...blocking.map(({ y, h }) => y + h))
  }
  push(one, all, was)
}

/** `first` 的位置已經決定，讓擋到的依序讓開。有 `was` (原本的範圍) 時，在它右邊的先試著往右。 */
function push(first: Cells, all: readonly Cells[], was: Cells | null) {
  const fixed = [{ cells: first, was }]
  for (const mover of fixed) {
    const hit = all.filter((other) => overlaps(mover.cells, other) && !fixed.some(({ cells }) => cells === other)).sort(byPlace)
    for (const cells of hit) {
      const before = { ...cells }
      const collision = () => fixed.find((other) => overlaps(other.cells, cells))?.cells
      const isRight = mover.was && cells.x >= mover.was.x + mover.was.w && cells.y < mover.was.y + mover.was.h
      if (isRight) for (let other; (other = collision()); ) cells.x = other.x + other.w
      const fits = isRight && cells.x + cells.w <= COLUMNS
      if (!fits) {
        cells.x = before.x
        for (let other; (other = collision()); ) cells.y = other.y + other.h
      }
      fixed.push({ cells, was: fits ? before : null })
    }
  }
}

/** 使用者把一個群組放到 `target`；只擋到一個而且換得過去時對調，否則擋到的往下讓。 */
export function move(placed: Placed, id: string, target: Cells): Placed {
  return swap(placed, id, target, (other) => ({ ...other, x: placed.get(id)!.x, y: placed.get(id)!.y })) ?? put(placed, id, target)
}

/** 往旁邊移一格；擋到一個時和它互換先後，才不會一直推著它走。 */
export function step(placed: Placed, id: string, dx: number, dy: number): Placed {
  const from = placed.get(id)!
  const target = { ...from, x: from.x + dx, y: from.y + dy }
  const hit = hits(placed, id, target)
  if (hit.length === 1) {
    const other = placed.get(hit[0])!
    const [start, length] = dx === 0 ? (['y', 'h'] as const) : (['x', 'w'] as const)
    const first = Math.min(from[start], other[start])
    const forward = dx + dy > 0
    const jumped = { ...from, [start]: forward ? first + other[length] : first }
    const back = { ...other, [start]: forward ? first : first + from[length] }
    const swapped = swap(placed, id, jumped, () => back)
    if (swapped) return swapped
  }
  return put(placed, id, target)
}

const hits = (placed: Placed, id: string, target: Cells): string[] =>
  [...placed].filter(([other, cells]) => other !== id && overlaps(target, cells)).map(([other]) => other)

function swap(placed: Placed, id: string, target: Cells, place: (other: Cells) => Cells): Placed | null {
  const hit = hits(placed, id, target)
  if (hit.length !== 1) return null
  const next = new Map(placed).set(id, target).set(hit[0], place(placed.get(hit[0])!))
  return isValid(next) ? next : null
}

function put(placed: Placed, id: string, target: Cells): Placed {
  const next = new Map([...placed].map(([other, cells]) => [other, { ...cells }]))
  Object.assign(next.get(id)!, target)
  push(next.get(id)!, [...next.values()], null)
  return next
}

/** 都在格線內，也沒有重疊。 */
function isValid(placed: Placed): boolean {
  const all = [...placed.values()]
  return all.every((one, index) => one.x >= 0 && one.x + one.w <= COLUMNS && one.y >= 0 && !all.slice(0, index).some((other) => overlaps(one, other)))
}

/**
 * 使用者調整後，`shown` 變成 `wanted` 時要存的位置。
 *
 * 只有真的被調整的群組換位置；因為展開等原因暫時移開的仍存原本的，之後才回得去。
 * 這樣算不出 `wanted` 時，才全部改存現在看到的樣子。
 */
export function remember(pieces: readonly Piece[], shown: Placed, wanted: Placed): Placed {
  const next: Placed = new Map()
  const changed: string[] = []
  for (const { id, at } of pieces) {
    if (isSame(shown.get(id)!, wanted.get(id)!)) next.set(id, at)
    else changed.push(id)
  }
  for (const id of changed.sort((a, b) => byPlace(wanted.get(a)!, wanted.get(b)!))) {
    const cells = wanted.get(id)!
    // 緊貼著別人時，存的位置也要緊貼，那個群組收合後才會一起靠回去
    const near = [...next].map(([other, at]) => ({ at, now: wanted.get(other)! }))
    const left = near.filter(({ now }) => now.x + now.w === cells.x && now.y < cells.y + cells.h && cells.y < now.y + now.h)
    const above = near.filter(({ now }) => now.y + now.h === cells.y && now.x < cells.x + cells.w && cells.x < now.x + now.w)
    next.set(id, {
      ...cells,
      x: left.length > 0 ? Math.max(...left.map(({ at }) => at.x + at.w)) : cells.x,
      y: above.length > 0 ? Math.max(...above.map(({ at }) => at.y + at.h)) : cells.y,
    })
  }
  if (!isValid(next)) return wanted
  const again = settle(pieces.map(({ id }) => ({ id, at: next.get(id)!, size: wanted.get(id)! })))
  return [...wanted].every(([id, cells]) => isSame(again.get(id)!, cells)) ? next : wanted
}

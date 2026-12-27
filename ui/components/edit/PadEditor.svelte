<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import {
    cellsMoved,
    clampSize,
    freeCells,
    insideGrid,
    maxRows,
    movePad,
    resizePad,
    usedRows,
    type Area,
    type PlacedPad,
  } from '../../layout/pads.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import type { PadView } from '../../state/view.ts'
  import Pad from '../Pad.svelte'
  import PadGrid from '../PadGrid.svelte'
  import { textFits } from './pad-measure.ts'

  let { editor, pads }: { editor: Editor; pads: PadView[] } = $props()

  /** 標題列、分頁、推桿區 (至少 270px) 與各層外框要留的高度，剩下的才給按鈕。 */
  const RESERVED = 420
  /** 移動超過這個距離才算拖曳，手抖不會誤移。 */
  const DRAG_START = 5

  interface Drag {
    pad: PadView
    resizing: boolean
    element: HTMLElement
    grid: HTMLElement
    fromX: number
    fromY: number
    dx: number
    dy: number
    moved: boolean
    /** 放開後的位置；null 是不能放在這裡。 */
    result: PlacedPad[] | null
    /** 目前指著的格子。 */
    over: { x: number; y: number }
    limited: boolean
  }

  let available = $state(0)
  let drag = $state.raw<Drag | null>(null)
  /** 已經送出、核心還沒確認的位置；先顯示它，放開時才不會跳回去。 */
  let sent = $state.raw<PlacedPad[]>([])
  /** 放開拖曳後瀏覽器仍會送出點擊，不能當成選取。 */
  let ignoreClick = false

  const preview = $derived(drag?.resizing ? (drag.result ?? []) : sent)
  const shown = $derived(
    pads.map((pad) => {
      const place = preview.find(({ id }) => id === pad.id)
      const area: Area = place ? { x: place.x, y: place.y, w: place.w, h: place.h } : pad
      // 編輯時不顯示燈號，才看得出自訂的顏色；離線時也能編輯
      return { ...pad, ...area, lamp: 'none' as const, armed: false, enabled: true, failures: 0 }
    }),
  )
  const limit = $derived(maxRows(available, RESERVED, shown))
  /** 多留一列空格，才有地方放新的按鈕。 */
  const rows = $derived(Math.max(usedRows(shown), Math.min(limit, usedRows(shown) + 1)))
  const cells = $derived(freeCells(shown, rows))

  const selectedPad = $derived(editor.selection?.kind === 'pad' ? editor.selection.id : null)
  const selectedCell = $derived(editor.selection?.kind === 'newPad' ? editor.selection : null)

  function measure(grid: HTMLElement) {
    const content = grid.closest('main')!.parentElement!
    const update = () => (available = content.offsetTop + content.clientHeight)
    // 觀察器下一個畫面才會通知，先量一次，剛進入編輯時按鈕區才不會跳動
    update()
    const observer = new ResizeObserver(update)
    observer.observe(content)
    return () => observer.disconnect()
  }

  function onpointerdown(event: PointerEvent) {
    const target = event.target as Element
    const element = target.closest<HTMLElement>('[data-pad]')
    const pad = shown.find(({ id }) => id === element?.dataset.pad)
    if (event.button !== 0 || !element || !pad) return
    drag = {
      pad,
      resizing: !!target.closest('[data-resize]'),
      element,
      grid: element.parentElement!,
      fromX: event.clientX,
      fromY: event.clientY,
      dx: 0,
      dy: 0,
      moved: false,
      result: null,
      over: pad,
      limited: false,
    }
  }

  function onpointermove(event: PointerEvent) {
    if (!drag) return
    const [dx, dy] = [event.clientX - drag.fromX, event.clientY - drag.fromY]
    if (!drag.moved && !drag.resizing && Math.hypot(dx, dy) < DRAG_START) return
    const { pad, grid, resizing, element } = drag
    const gap = parseFloat(getComputedStyle(grid).columnGap)
    const moved = cellsMoved(dx, dy, grid.clientWidth, gap)
    if (resizing) {
      const { width, height } = clampSize(pad.w + moved.columns, pad.h + moved.rows)
      const fits = (w: number, h: number) => textFits(element, { w, h, fontSize: pad.fontSize })
      const resized = resizePad(pad.id, width, height, pads, limit, fits)
      const limited = resized?.w !== width || resized.h !== height
      drag = { ...drag, moved: true, result: resized && [resized], limited }
      return
    }
    const over = insideGrid({ ...pad, x: pad.x + moved.columns, y: pad.y + moved.rows }, rows)
    drag = { ...drag, dx, dy, moved: true, over, result: movePad(pad.id, over.x, over.y, pads, rows) }
  }

  function onpointerup() {
    if (!drag) return
    const { moved, result } = drag
    drag = null
    if (!moved) return
    ignoreClick = true
    setTimeout(() => (ignoreClick = false))
    if (result) void place(result)
  }

  async function place(places: PlacedPad[]) {
    sent = places
    await editor.placePads(places.map(({ id, x, y, w, h }) => ({ id, x, y, w, h })))
    if (sent === places) sent = []
  }

  function cancel(event: KeyboardEvent) {
    if (!drag || event.key !== 'Escape') return
    event.preventDefault()
    drag = null
  }

  function onkeydown(event: KeyboardEvent) {
    const [dx, dy] =
      { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key] ?? []
    const id = (event.target as Element).closest<HTMLElement>('[data-pad]')?.dataset.pad
    const pad = shown.find((other) => other.id === id)
    if (!pad || dx === undefined || dy === undefined) return
    event.preventDefault()
    const places = movePad(pad.id, pad.x + dx, pad.y + dy, shown, rows)
    if (places) void place(places)
  }
</script>

<svelte:window {onpointermove} {onpointerup} onpointercancel={() => (drag = null)} onkeydowncapture={cancel} />

<PadGrid {rows} attach={measure} {onpointerdown} {onkeydown}>
  {#each cells as { x, y } (`${x},${y}`)}
    <button
      type="button"
      class={['cell', { here: selectedCell?.x === x && selectedCell.y === y }]}
      data-cell
      title={t('addPadHere')}
      aria-label="{t('addPadHere')} ({x + 1}, {y + 1})"
      style:--x={x}
      style:--y={y}
      onclick={() => editor.toggleCell(x, y)}
    >
      <span>＋</span>
    </button>
  {/each}
  {#each shown as pad (pad.id)}
    {#snippet handle()}<span class="handle" data-resize></span>{/snippet}
    <Pad
      {pad}
      menuOpen={false}
      onpress={() => {}}
      onrelease={() => {}}
      onmenu={() => {}}
      edit={{
        selected: selectedPad === pad.id,
        dragging: drag?.moved === true && !drag.resizing && drag.pad.id === pad.id,
        limited: drag?.limited === true && drag.pad.id === pad.id,
        translate: drag?.moved && !drag.resizing && drag.pad.id === pad.id ? `${drag.dx}px ${drag.dy}px` : undefined,
        handle,
        onselect: () => !ignoreClick && editor.togglePad(pad.id),
      }}
    />
  {/each}
  {#if drag?.moved && !drag.resizing}
    <span
      class={['drop', { blocked: !drag.result }]}
      style:--x={drag.over.x}
      style:--y={drag.over.y}
      style:--w={drag.pad.w}
      style:--h={drag.pad.h}
    ></span>
  {/if}
</PadGrid>

<style>
  .cell,
  .drop {
    grid-row: calc(var(--y) + 1) / span var(--h, 1);
    grid-column: calc(var(--x) + 1) / span var(--w, 1);
    border: 1px dashed rgb(150 172 214 / 0.32);
    border-radius: 6px;
  }

  .cell {
    display: grid;
    place-items: center;
    min-width: 0;
    min-height: 0;
    padding: 0;
    background: none;
    color: var(--dim);
    font-size: 16px;

    span {
      opacity: 0.4;
    }

    &:is(:hover, :focus-visible, .here) {
      border-color: var(--live);
      color: var(--text);

      span {
        opacity: 1;
      }
    }
  }

  .drop {
    z-index: 2;
    border: 2px solid var(--live);
    background: color-mix(in srgb, var(--live) 18%, transparent);
    pointer-events: none;

    &.blocked {
      border-color: var(--hot);
      background: rgb(255 93 119 / 0.15);
    }
  }

  .handle {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 22px;
    height: 22px;
    opacity: 0.7;
    cursor: nwse-resize;
    touch-action: none;

    &::after {
      content: '';
      position: absolute;
      right: 4px;
      bottom: 4px;
      width: 8px;
      height: 8px;
      border: solid var(--text);
      border-width: 0 2px 2px 0;
    }
  }
</style>

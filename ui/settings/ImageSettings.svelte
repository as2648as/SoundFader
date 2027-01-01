<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import { moveImage, placeImage } from '../layout/backdrop.ts'
  import type { BackgroundChange } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'
  import LookFields from './LookFields.svelte'
  import NumberBox from './parts/NumberBox.svelte'
  import Pick from './parts/Pick.svelte'
  import Row from './parts/Row.svelte'
  import Wide from './parts/Wide.svelte'

  let { panel, scenery }: { panel: Panel; scenery: Scenery } = $props()

  const DEFAULT = {
    image: { blur: 0, dim: 65, saturation: 100 },
    place: { fit: 'fill', zoom: 100, x: 50, y: 50 },
  } as const
  /** 方向鍵每次移動的距離，單位是視窗上的 px；加按 Shift 微調。 */
  const STEP = 20
  const FINE_STEP = 4

  const { image: look, place } = $derived(panel.settings.background)
  const chosen = $derived(panel.remembered.image)
  const update = (background: BackgroundChange) => panel.updateSettings({ background })
  const preview = (background: BackgroundChange) => panel.previewSettings({ background })
  const move = (to: BackgroundChange['place']) => update({ place: to })

  let failed = $state(false)
  let choosing = $state(false)
  /** 視窗大小；預覽和它同比例，看到的就是實際的裁切。 */
  let view = $state({ width: innerWidth, height: innerHeight })
  let shown = $state(0)
  const ratio = $derived(shown / view.width)
  const image = $derived(chosen && scenery.image)

  async function choose() {
    choosing = true
    failed = false
    try {
      const { name } = await panel.request('image.choose', {})
      // 檔名相同時設定沒有改變，但內容可能不同
      if (name !== null) await scenery.showImage(panel.settings.background.image)
    } catch {
      failed = true
    }
    choosing = false
  }

  function moveBy(dx: number, dy: number) {
    if (image) move(moveImage(view, image.canvas, place, dx, dy))
  }

  /** 上一次的滑鼠位置；沒有在拖曳時是 null。 */
  let last: { x: number; y: number } | null = null

  function onpointerdown(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (event.button !== 0) return
    event.currentTarget.setPointerCapture(event.pointerId)
    last = { x: event.clientX, y: event.clientY }
  }

  function onpointermove({ clientX: x, clientY: y }: PointerEvent) {
    if (!last) return
    moveBy((x - last.x) / ratio, (y - last.y) / ratio)
    last = { x, y }
  }

  function onkeydown(event: KeyboardEvent) {
    const direction = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key]
    if (!direction) return
    event.preventDefault()
    const step = event.shiftKey ? FINE_STEP : STEP
    moveBy(direction[0] * step, direction[1] * step)
  }

  /** 縮小的副本；和視窗用同一張算好的圖。 */
  const draw = (canvas: HTMLCanvasElement) => {
    if (!image || shown === 0) return
    const size = { width: shown, height: view.height * ratio }
    canvas.width = Math.round(size.width * devicePixelRatio)
    canvas.height = Math.round(size.height * devicePixelRatio)
    const { left, top, scale } = placeImage(size, image.canvas, place)
    const context = canvas.getContext('2d')!
    context.scale(devicePixelRatio, devicePixelRatio)
    context.drawImage(image.canvas, left, top, image.canvas.width * scale, image.canvas.height * scale)
  }
</script>

<svelte:window onresize={() => (view = { width: innerWidth, height: innerHeight })} />

<Row
  title={t('image')}
  note={failed ? t('imageFailed') : (chosen?.name ?? t('imageMissing'))}
  bad={failed}
  live={failed ? 'alert' : undefined}
>
  <button type="button" disabled={choosing} onclick={choose}>{t('chooseImage')}</button>
</Row>
{#if chosen}
  <Row title={t('imagePosition')} note={t('moveImage')} />
  <Wide>
    <!-- 可以拖曳與用方向鍵操作，所以要能取得焦點 -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="position"
      role="group"
      tabindex="0"
      aria-label={t('imagePosition')}
      style:aspect-ratio="{view.width} / {view.height}"
      style:max-width="{Math.round((200 * view.width) / view.height)}px"
      bind:clientWidth={shown}
      {onpointerdown}
      {onpointermove}
      onlostpointercapture={() => (last = null)}
      {onkeydown}
    >
      <canvas {@attach draw}></canvas>
    </div>
  </Wide>
{/if}
<Row title={t('imageFit')} disabled={!chosen}>
  <Pick
    label={t('imageFit')}
    options={[
      { value: 'fill', label: t('fitFill') },
      { value: 'contain', label: t('fitContain') },
    ]}
    value={place.fit}
    onchange={(fit) => move({ fit })}
  />
</Row>
<Row title={t('zoom')} disabled={!chosen}>
  <NumberBox label={t('zoom')} min={100} max={300} unit="%" value={place.zoom} onpreview={(zoom) => preview({ place: { zoom } })} onchange={(zoom) => move({ zoom })} />
</Row>
<LookFields {look} disabled={!chosen} onpreview={(image) => preview({ image })} onchange={(image) => update({ image })} />
<Row title={t('resetImage')} disabled={!chosen}>
  <button type="button" onclick={() => update(DEFAULT)}>{t('reset')}</button>
</Row>

<style>
  .position {
    border: 1px solid var(--set-line);
    border-radius: 6px;
    background: var(--bg);
    overflow: hidden;
    cursor: grab;
    touch-action: none;

    &:active {
      cursor: grabbing;
    }
  }

  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }
</style>

<script lang="ts">
  import Field from '../components/base/Field.svelte'
  import RangeField from '../components/base/RangeField.svelte'
  import Segmented from '../components/base/Segmented.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { moveImage, placeImage } from '../layout/backdrop.ts'
  import type { Settings } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'

  let { panel, scenery }: { panel: Panel; scenery: Scenery } = $props()

  const DEFAULT = { fit: 'fill', zoom: 100, x: 50, y: 50, blur: 0, dim: 60, saturation: 100 } as const
  /** 方向鍵每次移動的距離，單位是視窗上的 px；加按 Shift 微調。 */
  const STEP = 20
  const FINE_STEP = 4

  const look = $derived(panel.settings.image)
  const chosen = $derived(panel.remembered.image)
  const update = (image: Partial<Settings['image']>) => panel.updateSettings({ image })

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
      if (name !== null) await scenery.showImage(panel.settings.image)
    } catch {
      failed = true
    }
    choosing = false
  }

  function move(dx: number, dy: number) {
    if (image) update(moveImage(view, image.canvas, look, dx, dy))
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
    move((x - last.x) / ratio, (y - last.y) / ratio)
    last = { x, y }
  }

  function onkeydown(event: KeyboardEvent) {
    const direction = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key]
    if (!direction) return
    event.preventDefault()
    const step = event.shiftKey ? FINE_STEP : STEP
    move(direction[0] * step, direction[1] * step)
  }

  /** 縮小的副本；和視窗用同一張算好的圖。 */
  const draw = (canvas: HTMLCanvasElement) => {
    if (!image || shown === 0) return
    const size = { width: shown, height: view.height * ratio }
    canvas.width = Math.round(size.width * devicePixelRatio)
    canvas.height = Math.round(size.height * devicePixelRatio)
    const { left, top, scale } = placeImage(size, image.canvas, look)
    const context = canvas.getContext('2d')!
    context.scale(devicePixelRatio, devicePixelRatio)
    context.drawImage(image.canvas, left, top, image.canvas.width * scale, image.canvas.height * scale)
  }
</script>

<svelte:window onresize={() => (view = { width: innerWidth, height: innerHeight })} />

<div class="file">
  <span>{chosen?.name ?? t('imageMissing')}</span>
  <button type="button" disabled={choosing} onclick={choose}>{t('chooseImage')}</button>
</div>
{#if failed}<small class="failed" role="alert">{t('imageFailed')}</small>{/if}
{#if chosen}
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
  <small class="note">{t('moveImage')}</small>
  <Field label={t('imageFit')} group>
    <Segmented
      label={t('imageFit')}
      options={[
        { value: 'fill', label: t('fitFill') },
        { value: 'contain', label: t('fitContain') },
      ]}
      value={look.fit}
      onchange={(fit) => update({ fit })}
    />
  </Field>
  <RangeField label={t('zoom')} min={100} max={300} unit="%" value={look.zoom} onchange={(zoom) => update({ zoom })} />
  <RangeField label={t('blur')} min={0} max={100} unit="%" value={look.blur} onchange={(blur) => update({ blur })} />
  <RangeField label={t('dim')} min={20} max={90} unit="%" value={look.dim} onchange={(dim) => update({ dim })} />
  <RangeField
    label={t('saturation')}
    min={0}
    max={200}
    unit="%"
    value={look.saturation}
    onchange={(saturation) => update({ saturation })}
  />
  <button type="button" class="reset" onclick={() => update(DEFAULT)}>{t('resetImage')}</button>
{/if}

<style>
  .file {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 10px;

    span {
      flex: 1;
      min-width: 0;
      color: var(--dim);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    button {
      flex: none;
    }
  }

  .failed {
    color: var(--warn);
    font-size: 12px;
  }

  .position {
    margin-top: 10px;
    border: 1px solid var(--line);
    border-radius: 9px;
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

  .reset {
    margin-top: 12px;
  }
</style>

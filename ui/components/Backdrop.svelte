<script lang="ts">
  import { placeImage } from '../layout/backdrop.ts'
  import type { Settings } from '../state/api.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'

  interface Props {
    scenery: Scenery
    settings: Settings
    /** 有沒有選好的圖片。 */
    hasImage: boolean
  }

  let { scenery, settings, hasImage }: Props = $props()

  const ratio = window.devicePixelRatio
  const kind = $derived(settings.background)
  const micaBlur = $derived(settings.micaBlur)
  const { blur, saturation, dim } = $derived(settings.image)
  let width = $state(0)
  let height = $state(0)

  $effect(() => {
    if (kind === 'mica') void scenery.showWallpaper(micaBlur)
  })
  $effect(() => {
    if (kind === 'image' && hasImage) void scenery.showImage({ ...settings.image, blur, saturation, dim })
  })

  const image = $derived(kind === 'image' && hasImage ? scenery.image : null)
  const place = $derived(image && width > 0 ? placeImage({ width, height }, image.canvas, settings.image) : null)

  const hold = (canvas: HTMLCanvasElement) => (box: HTMLElement) => box.replaceChildren(canvas)
</script>

<!-- 圖片都已經算好，這裡只用 transform 擺放，移動視窗時不必重畫 -->
<div
  class="backdrop {kind}"
  aria-hidden="true"
  style:--opacity={1 - settings.acrylicTransparency / 100}
  bind:clientWidth={width}
  bind:clientHeight={height}
>
  {#if kind === 'mica'}
    <div class="desktop" style:transform="translate({-scenery.origin.x / ratio}px, {-scenery.origin.y / ratio}px)">
      {#each scenery.panes as pane (pane.canvas)}
        <div
          class="screen"
          style:left="{pane.x / ratio}px"
          style:top="{pane.y / ratio}px"
          style:width="{pane.width / ratio}px"
          style:height="{pane.height / ratio}px"
          {@attach hold(pane.canvas)}
        ></div>
      {/each}
    </div>
  {:else if image && place}
    <div
      class="image"
      style:width="{image.canvas.width}px"
      style:height="{image.canvas.height}px"
      style:transform="translate({place.left}px, {place.top}px) scale({place.scale})"
      {@attach hold(image.canvas)}
    ></div>
  {/if}
</div>

<style>
  .backdrop {
    position: absolute;
    inset: 0;
    z-index: -1;
    background: var(--bg);
    overflow: hidden;
    pointer-events: none;
  }

  /* 後面是 Windows 的壓克力，這裡只決定透出多少 */
  .acrylic {
    background: rgb(13 16 23 / var(--opacity));
  }

  .desktop,
  .image {
    position: absolute;
    top: 0;
    left: 0;
    transform-origin: 0 0;
    will-change: transform;
  }

  .screen {
    position: absolute;
  }

  .backdrop :global(canvas) {
    display: block;
    width: 100%;
    height: 100%;
  }
</style>

<!-- 輸出清單與來源清單的橫向音量表。推桿的音量表由樣式插件畫 -->
<script lang="ts">
  import { lanesWidth } from '../layout/lanes.ts'
  import { useMeters } from './context.ts'

  interface Props {
    id: string
    scale: 'fader' | 'linear'
    /** 分開顯示的聲道；沒有時合併成一條。 */
    lanes?: readonly number[]
    horizontal?: boolean
  }

  let { id, scale, lanes = [], horizontal = false }: Props = $props()
  let { id }: { id: string } = $props()

  const board = useMeters()
  /** 兩個聲道一定放得下，不用量。 */
  const isMany = $derived(lanes.length > 2)
  let across = $state(0)
  const split = $derived(isMany ? across >= lanesWidth(lanes.length) : lanes.length > 0)
  const channels = $derived(split ? lanes : [undefined])

  function measure(meter: HTMLElement) {
    const observer = new ResizeObserver(() => (across = horizontal ? meter.clientHeight : meter.clientWidth))
    observer.observe(meter)
    return () => observer.disconnect()
  }

  const attach = (channel: number | undefined) => (bar: HTMLElement) => {
    const [cover, peak] = bar.children as Iterable<HTMLElement | undefined>
    return board.meter({ id, channel, scale, horizontal }, cover!, peak ?? null)
  }
</script>

<span class={['meter', scale, { horizontal, split, many: isMany }]} aria-hidden="true" {@attach isMany && measure}>
  {#each channels as channel (channel)}
    <span class="bar" {@attach attach(channel)}>
      <span class="cover"></span>
      {#if !horizontal}<span class="peak"></span>{/if}
    </span>
  {/each}
<span class="meter" aria-hidden="true">
  <span class="cover" {@attach (cover) => board.cover({ id, scale: 'linear' }, () => true, cover)}></span>
</span>

<style>
  /* 圓角邊緣是半透明的，遮罩蓋不滿就會漏出漸層的紅色。所以漸層內縮 2px，遮罩外擴 1px */
  .meter {
    display: flex;
    gap: 2px;
    position: relative;
    display: block;
    width: 100%;
    height: 100%;
    border-radius: inherit;
  }

  .meter.horizontal {
    flex-direction: column;
  }

  .many {
    gap: 1px;
  }

  /* 圓角邊緣是半透明的，遮罩蓋不滿就會漏出漸層的紅色。所以漸層內縮 2px，遮罩外擴 1px */
  .bar {
    --colors: #1fae8f 0 60%, #d9c84a 80%, #ff5d77 97%;

    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    border-radius: inherit;
    overflow: hidden;
    background: linear-gradient(0deg, var(--colors)) 50% 100% / 100% calc(100% - 4px) no-repeat var(--groove);
  }

  .split .bar {
    border-radius: 2px;
  }

  .many.split .bar {
    border-radius: 1px;
  }

  .fader .bar {
    --colors: #1fae8f 0 50%, #d9c84a 67%, #ff5d77 77%;
  }

  .horizontal .bar {
    background: linear-gradient(90deg, var(--colors)) 0 50% / calc(100% - 4px) 100% no-repeat var(--groove);
    background: linear-gradient(90deg, #1fae8f 0 60%, #d9c84a 80%, #ff5d77 97%) 0 50% / calc(100% - 4px) 100% no-repeat
      var(--groove);
  }

  .cover {
    position: absolute;
    inset: -1px;
    background: var(--groove);
    transform-origin: top;
    will-change: transform;
  }

  .horizontal .cover {
    transform-origin: right;
  }

  .peak {
    position: absolute;
    inset: 0;
    transform: translateY(100%);
    will-change: transform;
  }

  .peak::before {
    content: '';
    position: absolute;
    inset: 0 0 auto;
    height: 2px;
    background: #fff;
  }
</style>

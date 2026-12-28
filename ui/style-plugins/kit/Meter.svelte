<!-- 綠、黃、紅漸層的音量表，填滿外層元素。各聲道分開時一條一個聲道，太窄就合併成一條 -->
<script lang="ts">
  import type { Channel, Meter } from '../api.ts'
  import { lanesWidth } from './lanes.ts'

  interface Props {
    channel: Channel
    meter: Meter
    /** `fader` 和推桿的位置相同；`linear` 是獨立的音量表。 */
    scale?: 'fader' | 'linear'
    /** 各聲道分開。 */
    split?: boolean
  }

  let { channel, meter, scale = 'fader', split = false }: Props = $props()

  /** 兩個聲道一定放得下，不用量。 */
  const isMany = $derived(split && channel.lanes.length > 2)
  let across = $state(0)
  const isSplit = $derived(isMany ? across >= lanesWidth(channel.lanes.length) : split)
  const lanes = $derived(isSplit ? channel.lanes : [undefined])

  function measure(element: HTMLElement) {
    const observer = new ResizeObserver(() => (across = Math.min(element.clientHeight, element.clientWidth)))
    observer.observe(element)
    return () => observer.disconnect()
  }
</script>

<span
  class={['meter', scale, { horizontal: channel.horizontal, split: isSplit, many: isMany }]}
  aria-hidden="true"
  {@attach isMany && measure}
>
  {#each lanes as lane (lane)}
    {const bar = $derived(meter.of({ lane, scale }))}
    <span class="bar">
      <span class="cover" {@attach bar.cover}></span>
      {#if !channel.horizontal}<span class="peak" {@attach bar.peak}></span>{/if}
    </span>
  {/each}
</span>

<style>
  .meter {
    display: flex;
    gap: 2px;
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
  }

  .cover {
    position: absolute;
    inset: -1px;
    background: var(--groove);
    will-change: transform;
  }

  .peak {
    position: absolute;
    inset: 0;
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

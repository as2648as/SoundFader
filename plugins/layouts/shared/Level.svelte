<!-- 名稱下方的小音量表；沒有總輸出時保留位置，名稱才會對齊 -->
<script lang="ts">
  import type { Host } from '../../../ui/layout-plugins/view.ts'

  let { host, id }: { host: Host; id: string | null } = $props()

  const meter = $derived(id === null ? null : host.meter(id, 'horizontal').of({ scale: 'linear' }))
</script>

<span class={['level', { empty: !meter }]} aria-hidden="true">
  {#if meter}<span class="cover" {@attach meter.cover}></span>{/if}
</span>

<style>
  /* 圓角邊緣是半透明的，遮罩蓋不滿就會漏出漸層的紅色。所以漸層內縮 2px，遮罩外擴 1px */
  .level {
    position: relative;
    display: block;
    height: 4px;
    margin-top: 2px;
    border-radius: 2px;
    overflow: hidden;
    background: linear-gradient(90deg, #1fae8f 0 60%, #d9c84a 80%, #ff5d77 97%) 0 50% / calc(100% - 4px) 100% no-repeat
      var(--groove);

    &.empty {
      visibility: hidden;
    }
  }

  .cover {
    position: absolute;
    inset: -1px;
    background: var(--groove);
    will-change: transform;
  }
</style>

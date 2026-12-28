<!-- 輸出清單與來源清單的橫向音量表。推桿的音量表由樣式插件畫 -->
<script lang="ts">
  import { useMeters } from './context.ts'

  let { id }: { id: string } = $props()

  const board = useMeters()
</script>

<span class="meter" aria-hidden="true">
  <span class="cover" {@attach (cover) => board.cover({ id, scale: 'linear' }, () => true, cover)}></span>
</span>

<style>
  /* 圓角邊緣是半透明的，遮罩蓋不滿就會漏出漸層的紅色。所以漸層內縮 2px，遮罩外擴 1px */
  .meter {
    position: relative;
    display: block;
    width: 100%;
    height: 100%;
    border-radius: inherit;
    overflow: hidden;
    background: linear-gradient(90deg, #1fae8f 0 60%, #d9c84a 80%, #ff5d77 97%) 0 50% / calc(100% - 4px) 100% no-repeat
      var(--groove);
  }

  .cover {
    position: absolute;
    inset: -1px;
    background: var(--groove);
    will-change: transform;
  }
</style>

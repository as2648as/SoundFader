<!-- 一段設定：可以有小標題，下面是幾張卡片 -->
<script lang="ts">
  import type { Snippet } from 'svelte'

  let { title, children }: { title?: string; children: Snippet } = $props()
</script>

{#if title}<h3>{title}</h3>{/if}
<div class="cards" data-cards>{@render children()}</div>

<style>
  h3 {
    margin: 28px 0 8px;
    font-size: 14px;
    font-weight: 600;
    line-height: 20px;
  }

  /* 沒有小標題的一段接在後面時，和同一段的卡片一樣近 */
  :global([data-cards]) + .cards {
    margin-top: 4px;
  }

  .cards {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
  }
</style>

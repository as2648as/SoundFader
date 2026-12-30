<!-- 編輯版面時，表示可以拖曳換順序 -->
<script lang="ts">
  const ROWS = [3, 9, 15]
</script>

<svg width="8" height="14" viewBox="0 0 10 18" aria-hidden="true">
  {#each ROWS as y (y)}<circle cx="2" cy={y} r="1.5" /><circle cx="8" cy={y} r="1.5" />{/each}
</svg>

<style>
  svg {
    display: block;
    flex: none;
    fill: currentColor;
    opacity: 0.6;
    pointer-events: none;
  }
</style>

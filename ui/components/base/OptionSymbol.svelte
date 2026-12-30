<!-- 插件提供的選項圖示：只取形狀，顏色跟著文字 -->
<script lang="ts">
  let { image }: { image: string | null | undefined } = $props()
</script>

{#if image}<span class="symbol" style:mask-image={`url("${image}")`} aria-hidden="true"></span>{/if}

<style>
  span {
    flex: none;
    width: 14px;
    height: 14px;
    background: currentColor;
    mask: center / contain no-repeat;
  }
</style>

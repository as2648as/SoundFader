<!-- 卡片裡整列寬的內容；左緣和標題同一條線 -->
<script lang="ts">
  import type { Snippet } from 'svelte'

  let { children }: { children: Snippet } = $props()
</script>

<div class="wide">{@render children()}</div>

<style>
  .wide {
    min-width: 0;
    padding: 12px var(--set-pad) 12px calc(var(--set-pad) + var(--set-icon) + var(--set-gap));
  }
</style>

<script lang="ts">
  import type { Snippet } from 'svelte'

  interface Props {
    rows: number
    children: Snippet
    onpointerdown?: (event: PointerEvent) => void
    onkeydown?: (event: KeyboardEvent) => void
  }

  let { rows, children, onpointerdown, onkeydown }: Props = $props()
</script>

<!-- 事件來自裡面的按鈕，格線本身不能操作 -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="grid" style:--rows={rows} {onpointerdown} {onkeydown}>{@render children()}</div>

<style>
  .grid {
    display: grid;
    grid-template-rows: repeat(var(--rows), 42px);
    grid-template-columns: repeat(8, minmax(0, 1fr));
    gap: 8px;
  }

  @container content (max-width: 640px) {
    .grid {
      column-gap: 4px;
    }
  }
</style>

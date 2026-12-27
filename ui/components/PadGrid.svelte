<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Attachment } from 'svelte/attachments'

  interface Props {
    rows: number
    children: Snippet
    attach?: Attachment<HTMLElement>
    onpointerdown?: (event: PointerEvent) => void
    onkeydown?: (event: KeyboardEvent) => void
  }

  let { rows, children, attach, onpointerdown, onkeydown }: Props = $props()
</script>

<!-- 事件來自裡面的按鈕，格線本身不能操作 -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="grid" style:--rows={rows} {onpointerdown} {onkeydown} {@attach attach}>{@render children()}</div>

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

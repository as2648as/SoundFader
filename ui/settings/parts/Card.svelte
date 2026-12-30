<!--
  一張卡片是一列加上它的附屬內容：子項目 (同樣的列)，或整列寬的圖。
  有 `open` 時按標題列展開，展開後捲到看得到整張卡片。
-->
<script lang="ts">
  import { tick, type ComponentProps, type Snippet } from 'svelte'
  import Row from './Row.svelte'

  interface Props extends Omit<ComponentProps<typeof Row>, 'toggle' | 'children'> {
    /** 標題列的控制項。 */
    control?: Snippet
    /** 收合時看得到的摘要；有寫就可以展開。 */
    summary?: string
    /** 一開始是否展開。 */
    open?: boolean
    onopen?: (open: boolean) => void
    children?: Snippet
  }

  let { control, summary, open: initial, onopen, children, ...row }: Props = $props()

  // svelte-ignore state_referenced_locally
  let open = $state(initial ?? false)
  let card: HTMLElement

  async function toggle() {
    open = !open
    onopen?.(open)
    if (!open) return
    await tick()
    const pane = card.closest('.scroll')
    // 比畫面高時從標題開始
    card.scrollIntoView({ block: pane && card.offsetHeight > pane.clientHeight ? 'start' : 'nearest' })
  }
</script>

<section class="card" bind:this={card}>
  {#if summary !== undefined}
    <Row {...row} toggle={{ open, summary, onchange: toggle }} />
    {#if open}{@render children?.()}{/if}
  {:else}
    <Row {...row} children={control} />
    {@render children?.()}
  {/if}
</section>

<style>
  .card {
    min-width: 0;
    border: 1px solid var(--set-line);
    border-radius: 8px;
    background: var(--set-card);
    overflow: clip;

    > :global(* + *) {
      border-top: 1px solid var(--set-line);
    }

    /* 子項目矮一點 */
    > :global(* ~ .row) {
      min-height: var(--set-sub);
      padding-block: 8px;
    }
  }
</style>

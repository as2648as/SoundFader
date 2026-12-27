<script lang="ts">
  /** 可以拖曳的圓點；`wide` 是橫排，疊在直向推桿的上緣；`small` 放在輸出名稱旁。 */
  let { wide = false, small = false }: { wide?: boolean; small?: boolean } = $props()

  const DOTS = [3, 9, 15]
</script>

{#if wide}
  <svg width="18" height="10" viewBox="0 0 18 10" aria-hidden="true">
    {#each DOTS as at (at)}<circle cx={at} cy="2" r="1.5" /><circle cx={at} cy="8" r="1.5" />{/each}
  </svg>
{:else}
  <svg width={small ? 8 : 10} height={small ? 14 : 18} viewBox="0 0 10 18" aria-hidden="true">
    {#each DOTS as at (at)}<circle cx="2" cy={at} r="1.5" /><circle cx="8" cy={at} r="1.5" />{/each}
  </svg>
{/if}

<style>
  svg {
    display: block;
    fill: currentColor;
    stroke: none;
  }
</style>

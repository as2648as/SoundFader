<script lang="ts">
  import type { Snippet } from 'svelte'

  interface Props {
    title: string
    /** 標題下方的說明。 */
    note?: string
    children: Snippet
  }

  let { title, note, children }: Props = $props()
</script>

<section>
  <h3>{title}</h3>
  {#if note}<small>{note}</small>{/if}
  {@render children()}
</section>

<style>
  section:not(:first-child) {
    margin-top: var(--section-gap, 26px);
  }

  h3 {
    margin: 0 0 var(--section-title-gap, 10px);
    font-size: 13px;
    font-weight: 600;
  }

  small,
  section > :global(small) {
    display: block;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }

  small {
    margin-bottom: 10px;
  }

  section > :global(small:not(:first-child)) {
    margin-top: 6px;
  }

  h3 + small {
    margin-top: 0;
  }

  section > :global(.field:not(:has(+ .field))) {
    border-bottom: 0;
  }
</style>

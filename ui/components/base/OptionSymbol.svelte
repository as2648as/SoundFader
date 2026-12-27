<script lang="ts" module>
  /** 插件的 `symbol` 可以使用的代號。 */
  const PATHS: Record<string, string> = {
    check: 'M1.8 8a6.2 6.2 0 1 0 12.4 0a6.2 6.2 0 1 0-12.4 0M5.2 8.2l2 2 3.7-4.2',
    phone:
      'M5.3 2.4 3.6 2.7c-.7.1-1.2.8-1.1 1.5.5 4.9 4.4 8.8 9.3 9.3.7.1 1.4-.4 1.5-1.1l.3-1.7-3-1.4-1.3 1.3C7.6 9.8 6.2 8.4 5.4 6.7l1.3-1.3z',
    spatial:
      'M5.6 6.3a2.4 2.4 0 1 0 4.8 0a2.4 2.4 0 1 0-4.8 0M4 13.5c.4-2 2-3.2 4-3.2s3.6 1.2 4 3.2M3.6 3.2a5.2 5.2 0 0 0 0 6.2M12.4 3.2a5.2 5.2 0 0 1 0 6.2',
  }
</script>

<script lang="ts">
  let { name }: { name: string | null | undefined } = $props()

  const path = $derived(name ? PATHS[name] : undefined)
</script>

{#if path}<svg class="symbol" viewBox="0 0 16 16" aria-hidden="true"><path d={path} /></svg>{/if}

<style>
  svg {
    flex: none;
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>

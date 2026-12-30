<script lang="ts">
  import type { IconState } from '../../../ui/layout-plugins/view.ts'

  let { icon }: { icon: IconState } = $props()
</script>

{#if 'image' in icon}
  <img src={icon.image} alt="" draggable="false" />
{:else}
  <svg viewBox="0 0 24 24" aria-hidden="true"><path d={icon.path} /></svg>
{/if}

<style>
  svg,
  img {
    display: block;
    flex: none;
    width: var(--icon-size, 18px);
    height: var(--icon-size, 18px);
  }

  img {
    border-radius: 4px;
  }
</style>

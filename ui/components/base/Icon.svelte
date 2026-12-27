<script lang="ts">
  import type { Icon } from '../../state/view.ts'
  import { DEFAULT_ICON, ICONS, type IconName } from './icons.ts'

  let { icon }: { icon: Icon } = $props()

  const path = $derived.by(() => {
    const known = icon.kind === 'builtin' && icon.name in ICONS
    return ICONS[known ? (icon.name as IconName) : DEFAULT_ICON]
  })
</script>

{#if icon.kind === 'image'}
  <img src={icon.url} alt="" draggable="false" />
{:else}
  <svg viewBox="0 0 24 24" aria-hidden="true"><path d={path} /></svg>
{/if}

<style>
  svg,
  img {
    flex: none;
    width: var(--icon-size, 20px);
    height: var(--icon-size, 20px);
  }

  img {
    border-radius: 4px;
  }
</style>

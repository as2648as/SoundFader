<script lang="ts">
  import Icon from './Icon.svelte'
  import { ICONS, type IconName } from './icons.ts'

  interface Props {
    label: string
    /** 沒有選擇內建圖示時是 null，例如使用插件提供的圖示。 */
    value: string | null
    onchange: (name: IconName) => void
  }

  let { label, value, onchange }: Props = $props()

  const names = Object.keys(ICONS) as IconName[]
</script>

<div class="picker" role="group" aria-label={label}>
  {#each names as name (name)}
    <button type="button" title={name} aria-label={name} aria-pressed={name === value} onclick={() => onchange(name)}>
      <Icon icon={{ kind: 'builtin', name }} />
    </button>
  {/each}
</div>

<style>
  .picker {
    --icon-size: 18px;

    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 4px;
  }

  button {
    display: grid;
    place-items: center;
    padding: 0;

    &[aria-pressed='true'] {
      border-color: var(--live);
      box-shadow: inset 0 0 0 1px var(--live);
    }
  }
</style>

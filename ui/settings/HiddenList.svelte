<script lang="ts">
  import Icon from '../components/base/Icon.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { HiddenItem } from '../state/hidden.ts'

  let { items }: { items: HiddenItem[] } = $props()
</script>

{#if items.length > 0}
  <h4>{t('hiddenItems')}</h4>
  <ul>
    {#each items as { key, icon, name, note, show } (key)}
      <li>
        <Icon {icon} />
        <span>{name}<small>{note}</small></span>
        <button type="button" aria-label="{t('showAgain')} {name}" onclick={show}>{t('showAgain')}</button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  h4 {
    margin: 12px 0 0;
    color: var(--dim);
    font-size: 12px;
    font-weight: 400;
  }

  ul {
    margin: 0 0 12px;
    padding: 0 0 0 12px;
    list-style: none;
  }

  li {
    --icon-size: 18px;

    display: flex;
    align-items: center;
    gap: 7px;
    min-height: 48px;
    border-bottom: 1px solid var(--line);
  }

  span {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  small {
    display: block;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }

  button {
    flex: none;
  }
</style>

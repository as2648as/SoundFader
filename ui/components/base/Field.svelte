<script lang="ts">
  import type { Snippet } from 'svelte'

  interface Props {
    label: string
    note?: string
    /** 控制項；放在同一個 label 內，點文字也能操作。 */
    children: Snippet
    /** 有多個控制項時用 div，避免點文字誤觸第一個。 */
    group?: boolean
  }

  let { label, note, children, group = false }: Props = $props()
</script>

<svelte:element
  this={group ? 'div' : 'label'}
  class="field"
  role={group ? 'group' : undefined}
  aria-label={group ? label : undefined}
>
  <span>{label}{#if note}<small>{note}</small>{/if}</span>
  <span class="control">{@render children()}</span>
</svelte:element>

<style>
  .field {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    min-height: var(--field-height, 48px);
    border-bottom: 1px solid var(--field-line, var(--line));
  }

  .control {
    flex: none;
    color: var(--dim);
  }

  small {
    display: block;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }
</style>

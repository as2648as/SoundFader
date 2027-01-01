<!-- 選排法與改它的選項；工具列的排法面板與設定的插件頁共用 -->
<script lang="ts">
  import { locale } from '../i18n/index.svelte.ts'
  import type { Layout, Option, OptionValue } from '../layout-plugins/api.ts'
  import { textOf, type Measured } from '../layout/arranging.ts'
  import type { Say } from '../state/api.ts'
  import SettingFields from './SettingFields.svelte'

  interface Props {
    layouts: readonly Layout[]
    /** 目前使用的排法，不一定在 `layouts` 裡。 */
    layout: Layout
    /** 目前的排法要列出的選項。 */
    fields: readonly Option[]
    /** 選項的值，已經補上預設值。 */
    options: Record<string, OptionValue>
    say: (say: Say) => string
    measured?: Measured
    onlayout: (id: string) => void
    onpreview: (key: string, value: OptionValue) => void
    onoption: (key: string, value: OptionValue) => void
  }

  let { layouts, layout, fields, options, say, measured, onlayout, onpreview, onoption }: Props = $props()
</script>

<div class="choices">
  <div class="layouts">
    {#each layouts as { id, name, icon } (id)}
      <button type="button" aria-pressed={id === layout.id} onclick={() => onlayout(id)}>
        <svg width="34" height="22" viewBox="0 0 34 22" aria-hidden="true"><path d={icon} /></svg>
        {textOf(name, locale.current)}
      </button>
    {/each}
  </div>
  {#if layouts.some(({ id }) => id === layout.id)}
    <div class="options">
      {#key layout.id}<SettingFields {fields} values={options} {say} {measured} {onpreview} onchange={onoption} />{/key}
    </div>
  {/if}
</div>

<style>
  .choices {
    display: grid;
    gap: 10px;
  }

  .options {
    min-width: 0;
  }

  .layouts {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 6px;
    margin-bottom: 2px;
  }

  button {
    display: grid;
    align-content: center;
    justify-items: center;
    gap: 5px;
    padding: 8px 2px 6px;
    font-size: 12px;
    line-height: 1.3;
    overflow-wrap: anywhere;

    &[aria-pressed='true'] {
      border-color: var(--live);
      background: color-mix(in srgb, var(--live) 14%, transparent);
    }

    svg {
      opacity: 0.85;
    }
  }
</style>

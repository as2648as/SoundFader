<!-- 選排法與改它的選項；工具列的排法面板與設定的插件頁共用 -->
<script lang="ts">
  import { locale, t } from '../i18n/index.svelte.ts'
  import type { Layout, OptionValue } from '../layout-plugins/api.ts'
  import { textOf } from '../layout/arranging.ts'
  import type { Say } from '../state/api.ts'
  import SettingFields from './SettingFields.svelte'

  interface Props {
    layouts: readonly Layout[]
    /** 目前使用的排法，不一定在 `layouts` 裡。 */
    layout: Layout
    /** 目前的排法的選項，已經補上預設值。 */
    options: Record<string, OptionValue>
    say: (say: Say) => string
    /** 釘選在工具列的排法。 */
    pinned: readonly string[]
    faderHeight?: number
    onlayout: (id: string) => void
    onpin: (id: string) => void
    onoption: (key: string, value: OptionValue) => void
  }

  let { layouts, layout, options, say, pinned, faderHeight, onlayout, onpin, onoption }: Props = $props()
</script>

<div class="choices">
  <div class="layouts" style:--columns={layouts.length === 4 ? 2 : 3}>
    {#each layouts as { id, name, icon } (id)}
      {const label = $derived(textOf(name, locale.current))}
      <div>
        <button type="button" class="layout" aria-pressed={id === layout.id} onclick={() => onlayout(id)}>
          <svg width="34" height="22" viewBox="0 0 34 22" aria-hidden="true"><path d={icon} /></svg>
          {label}
        </button>
        <button
          type="button"
          class="pin"
          aria-pressed={pinned.includes(id)}
          title={t('pinLayout')}
          aria-label={t('pinLayoutNamed', { name: label })}
          onclick={() => onpin(id)}
        >
          <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
            <path d="M6 1l1.5 3.2 3.5.4-2.6 2.4.7 3.5L6 8.8 2.9 10.5l.7-3.5L1 4.6l3.5-.4z" />
          </svg>
        </button>
      </div>
    {/each}
  </div>
  {#if layouts.some(({ id }) => id === layout.id)}
    <div class="options">
      {#key layout.id}<SettingFields fields={layout.options} values={options} {say} live {faderHeight} onchange={onoption} />{/key}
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
    grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
    gap: 6px;
    margin-bottom: 2px;

    > div {
      position: relative;
      display: grid;
    }
  }

  .layout {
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

  .pin {
    position: absolute;
    top: 2px;
    right: 2px;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    min-height: 0;
    padding: 0;
    border: 0;
    background: none;
    color: var(--dim);

    svg {
      fill: none;
      stroke: currentColor;
      stroke-width: 1.3;
    }

    &:is(:hover, :focus-visible) {
      color: var(--text);
    }

    &[aria-pressed='true'] {
      color: var(--live);

      svg {
        fill: currentColor;
      }
    }
  }
</style>

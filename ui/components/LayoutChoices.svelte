<!-- 選排法與改它的選項；工具列的「總覽排法」與設定的插件頁共用 -->
<script lang="ts">
  import { locale } from '../i18n/index.svelte.ts'
  import type { LayoutPlugin, OptionValue, Text } from '../layout-plugins/api.ts'
  import { textOf } from '../layout/arranging.ts'
  import Segmented from './base/Segmented.svelte'

  interface Props {
    layouts: readonly LayoutPlugin[]
    /** 目前使用的排法，不一定在 `layouts` 裡。 */
    layout: LayoutPlugin
    /** 目前的排法的選項，已經補上預設值。 */
    options: Record<string, OptionValue>
    onlayout: (id: string) => void
    onoption: (key: string, value: OptionValue) => void
  }

  let { layouts, layout, options, onlayout, onoption }: Props = $props()

  /** 選項超過這個數量時，並排的按鈕放不下。 */
  const MOST_BUTTONS = 5

  const say = (text: Text) => textOf(text, locale.current)
  const shown = $derived(layouts.some(({ id }) => id === layout.id) ? (layout.options ?? []) : [])
</script>

<div class="choices">
  <div class="layouts" style:--columns={layouts.length === 4 ? 2 : 3}>
    {#each layouts as { id, name, icon } (id)}
      <button type="button" aria-pressed={id === layout.id} onclick={() => onlayout(id)}>
        <svg width="34" height="22" viewBox="0 0 34 22" aria-hidden="true"><path d={icon} /></svg>
        {say(name)}
      </button>
    {/each}
  </div>

  {#each shown as option (`${layout.id} ${option.key}`)}
    {const label = $derived(say(option.label))}
    {const value = $derived(options[option.key])}
    {#if option.type === 'toggle'}
      <label class="check">
        <input
          type="checkbox"
          checked={value === true}
          onchange={(event) => onoption(option.key, event.currentTarget.checked)}
        />
        {label}
      </label>
    {:else if option.type === 'number'}
      <div>
        <div class="header"><span>{label}</span><span>{value}</span></div>
        <input
          type="range"
          min={option.min}
          max={option.max}
          step={option.step}
          value={Number(value)}
          aria-label={label}
          oninput={(event) => onoption(option.key, event.currentTarget.valueAsNumber)}
        />
      </div>
    {:else}
      {const choices = $derived(option.choices.map((choice) => ({ value: choice.value, label: say(choice.label) })))}
      <div class="choice">
        <span>{label}</span>
        {#if choices.length <= MOST_BUTTONS}
          <Segmented {label} options={choices} value={String(value)} onchange={(to) => onoption(option.key, to)} />
        {:else}
          <select aria-label={label} value={String(value)} onchange={(event) => onoption(option.key, event.currentTarget.value)}>
            {#each choices as choice (choice.value)}<option value={choice.value}>{choice.label}</option>{/each}
          </select>
        {/if}
      </div>
      {const note = $derived(option.choices.find((choice) => choice.value === value)?.note)}
      {#if note}<small>{say(note)}</small>{/if}
    {/if}
  {/each}
</div>

<style>
  .choices {
    display: grid;
    gap: 10px;
  }

  .layouts {
    display: grid;
    grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
    gap: 6px;
    margin-bottom: 2px;

    button {
      display: grid;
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
    }

    svg {
      opacity: 0.85;
    }
  }

  .choice {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 12px;
  }

  .header {
    display: flex;
    justify-content: space-between;
    margin-bottom: 6px;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 7px;
    cursor: pointer;
  }

  input[type='range'] {
    display: block;
    width: 100%;
    min-height: 24px;
    margin-inline: 2px -2px;
    padding: 0;
    border: 0;
    background: none;
    accent-color: var(--live);
  }

  input[type='checkbox'] {
    width: 16px;
    height: 16px;
    min-height: 0;
    accent-color: var(--live);
  }
</style>

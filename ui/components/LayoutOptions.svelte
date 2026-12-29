<!-- 目前的排法或一個小工具的選項；排法面板與設定的插件頁共用 -->
<script lang="ts">
  import { locale } from '../i18n/index.svelte.ts'
  import type { Layout, OptionValue, Text } from '../layout-plugins/api.ts'
  import { shownOptions, textOf } from '../layout/arranging.ts'
  import Segmented from './base/Segmented.svelte'

  interface Props {
    layout: Pick<Layout, 'id' | 'options'>
    /** 已經補上預設值。 */
    options: Record<string, OptionValue>
    /** 畫面上量到的推桿高度；看不到主畫面時沒有。 */
    faderHeight?: number
    onoption: (key: string, value: OptionValue) => void
  }

  let { layout, options, faderHeight, onoption }: Props = $props()

  /** 選項超過這個數量時，並排的按鈕放不下。 */
  const MOST_BUTTONS = 5

  const say = (text: Text) => textOf(text, locale.current)
</script>

{#each shownOptions(layout, options) as option (`${layout.id} ${option.key}`)}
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
    {const measured = $derived(option.measure === 'faderHeight' ? faderHeight : undefined)}
    {const shown = $derived(value === 'auto' ? Math.min(option.max, Math.max(option.min, Math.round(measured ?? option.min))) : Number(value))}
    {const isKnown = $derived(value !== 'auto' || measured !== undefined)}
    <div>
      <div class="header"><span>{label}</span><span>{isKnown ? [shown, option.unit].filter((part) => part !== undefined).join(' ') : ''}</span></div>
      <input
        type="range"
        min={option.min}
        max={option.max}
        step={option.step}
        value={shown}
        aria-label={label}
        oninput={(event) => onoption(option.key, event.currentTarget.valueAsNumber)}
      />
      {#if option.auto}
        <label class="check auto">
          <input
            type="checkbox"
            checked={value === 'auto'}
            onchange={(event) => onoption(option.key, event.currentTarget.checked ? 'auto' : shown)}
          />
          {say(option.auto)}
        </label>
      {/if}
    </div>
  {:else}
    {const choices = $derived(option.choices.map((choice) => ({ value: choice.value, label: say(choice.label) })))}
    <div class="choice">
      <span>{label}</span>
      {#if option.choices.every(({ icon }) => icon)}
        <Segmented {label} options={choices} value={String(value)} onchange={(to) => onoption(option.key, to)}>
          {#snippet icon(value)}
            <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={option.choices.find((choice) => choice.value === value)!.icon} /></svg>
          {/snippet}
        </Segmented>
      {:else if choices.length <= MOST_BUTTONS}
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

<style>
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

  .auto {
    margin-top: 8px;
  }

  small {
    display: block;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }

  input[type='range'] {
    display: block;
    width: calc(100% - 4px);
    min-height: 24px;
    margin-inline: 2px;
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

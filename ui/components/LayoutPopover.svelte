<script lang="ts">
  import { untrack } from 'svelte'
  import { locale, t } from '../i18n/index.svelte.ts'
  import type { LayoutPlugin, OptionValue } from '../layout-plugins/api.ts'
  import { textOf } from '../layout/arranging.ts'
  import { HEIGHT_RANGE } from '../layout/overview.ts'
  import type { Direction } from '../state/api.ts'
  import Segmented from './base/Segmented.svelte'

  interface Props {
    layouts: readonly LayoutPlugin[]
    /** 目前的排法。 */
    layout: LayoutPlugin
    /** 已經補上預設值。 */
    options: Record<string, OptionValue>
    direction: Direction
    /** null 是自動填滿視窗。 */
    height: number | null
    /** 量出畫面上實際的高度；自動時作為拉桿的起點。 */
    measure: () => number
    onlayout: (id: string) => void
    onoption: (key: string, value: OptionValue) => void
    onheight: (height: number | null) => void
    /** 重新開始；目前不能用時沒有。 */
    onreset?: () => void
  }

  let { layouts, layout, options, direction, height, measure, onlayout, onoption, onheight, onreset }: Props = $props()

  /** 選項超過這個數量時，並排的按鈕放不下。 */
  const MOST_BUTTONS = 5

  let measured = $state(untrack(() => measure()))

  // 換排法、方向或改回自動後，等畫面重新排好再量
  $effect(() => {
    void [layout, options, direction, height === null]
    const frame = requestAnimationFrame(() => (measured = measure()))
    return () => cancelAnimationFrame(frame)
  })

  const range = $derived(HEIGHT_RANGE[direction])
  const shown = $derived(height ?? Math.min(range[1], Math.max(range[0], Math.round(measured))))
  const say = (text: LayoutPlugin['name']) => textOf(text, locale.current)
</script>

<div class="popup scroll" data-popup role="group" aria-label={t('overviewLayout')}>
  <div class="header">{t('overviewLayout')}</div>
  {#if layouts.length === 0}<small>{t('noLayouts')}</small>{/if}
  <div class="layouts" style:--columns={layouts.length === 4 ? 2 : 3}>
    {#each layouts as { id, name, icon } (id)}
      <button type="button" aria-pressed={id === layout.id} onclick={() => onlayout(id)}>
        <svg width="34" height="22" viewBox="0 0 34 22" aria-hidden="true"><path d={icon} /></svg>
        {say(name)}
      </button>
    {/each}
  </div>

  {#each layout.options ?? [] as option (`${layout.id} ${option.key}`)}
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
    {/if}
  {/each}

  {#if layout.usesFaderHeight}
    <div class="header"><span>{t('faderHeight')}</span><span>{shown} px</span></div>
    <input
      type="range"
      min={range[0]}
      max={range[1]}
      value={shown}
      aria-label={t('faderHeight')}
      oninput={(event) => onheight(event.currentTarget.valueAsNumber)}
    />
    <label class="check">
      <input
        type="checkbox"
        checked={height === null}
        onchange={(event) => onheight(event.currentTarget.checked ? null : shown)}
      />
      {t('fillWindow')}
    </label>
  {/if}
  {#if onreset}
    <button type="button" class="reset" onclick={onreset}>{t('resetLayout')}</button>
  {/if}
</div>

<style>
  .popup {
    --segment-height: 28px;

    position: absolute;
    right: 10px;
    bottom: 49px;
    z-index: 15;
    width: min(300px, calc(100% - 20px));
    max-height: calc(100% - 98px);
    padding: 12px 14px;
    border: 1px solid var(--popup-line);
    border-radius: 9px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    font-size: 13px;
    overflow: hidden auto;
  }

  .header {
    display: flex;
    justify-content: space-between;
    margin-bottom: 6px;
  }

  small {
    color: var(--dim);
  }

  .layouts {
    display: grid;
    grid-template-columns: repeat(var(--columns), 1fr);
    gap: 6px;
    margin-bottom: 12px;

    button {
      display: grid;
      justify-items: center;
      gap: 5px;
      padding: 8px 2px 6px;
      font-size: 12px;
      line-height: 1.3;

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
    margin-bottom: 10px;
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

  .check {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-block: 8px 0;
    cursor: pointer;

    + :is(.header, .choice, .check) {
      margin-top: 10px;
    }
  }

  input[type='checkbox'] {
    width: 16px;
    height: 16px;
    min-height: 0;
    accent-color: var(--live);
  }

  .reset {
    width: 100%;
    margin-top: 12px;
  }
</style>

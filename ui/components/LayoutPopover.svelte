<script lang="ts">
  import { untrack } from 'svelte'
  import { locale, t } from '../i18n/index.svelte.ts'
  import type { Action, Layout, OptionValue } from '../layout-plugins/api.ts'
  import { textOf } from '../layout/arranging.ts'
  import { HEIGHT_RANGE } from '../layout/overview.ts'
  import type { Direction } from '../state/api.ts'
  import LayoutChoices from './LayoutChoices.svelte'

  interface Props {
    layouts: readonly Layout[]
    /** 目前的排法。 */
    layout: Layout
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
    /** 執行排法的動作。 */
    onaction: (action: Action) => void
    /** 編輯版面時才能重新開始排列。 */
    editing: boolean
  }

  let { layouts, layout, options, direction, height, measure, onlayout, onoption, onheight, onaction, editing }: Props = $props()

  let measured = $state(untrack(() => measure()))

  // 換排法、方向或改回自動後，等畫面重新排好再量
  $effect(() => {
    void [layout, options, direction, height === null]
    const frame = requestAnimationFrame(() => (measured = measure()))
    return () => cancelAnimationFrame(frame)
  })

  const range = $derived(HEIGHT_RANGE[direction])
  const actions = $derived((layout.actions ?? []).filter(({ scope }) => scope === 'overview'))
  /** 自己畫的排法不使用全域的推桿高度，也沒有主程式的編輯動作。 */
  const arranged = $derived('arrange' in layout ? layout : null)
  const canReset = $derived(editing && arranged?.edit?.reset)
  const shown = $derived(height ?? Math.min(range[1], Math.max(range[0], Math.round(measured))))
</script>

<div class="popup scroll" data-popup role="group" aria-label={t('overviewLayout')}>
  <div class="header">{t('overviewLayout')}</div>
  {#if layouts.length === 0}
    <small>{t('noLayouts')}</small>
  {:else}
    <LayoutChoices {layouts} {layout} {options} {onlayout} {onoption} />
  {/if}

  {#if arranged?.usesFaderHeight}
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
  {#if canReset || actions.length > 0}
    <div class="actions">
      {#each actions as { key, label } (key)}
        <button type="button" onclick={() => onaction({ kind: 'action', key })}>{textOf(label, locale.current)}</button>
      {/each}
      {#if canReset}
        <button type="button" onclick={() => onaction({ kind: 'reset' })}>{t('resetLayout')}</button>
      {/if}
    </div>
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
    margin: 10px 0 6px;
  }

  .header:first-of-type {
    margin-top: 0;
  }

  small {
    display: block;
    color: var(--dim);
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
  }

  input[type='checkbox'] {
    width: 16px;
    height: 16px;
    min-height: 0;
    accent-color: var(--live);
  }

  .actions {
    display: grid;
    gap: 6px;
    margin-top: 12px;
  }
</style>

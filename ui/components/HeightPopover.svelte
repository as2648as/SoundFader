<script lang="ts">
  import { untrack } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { HEIGHT_RANGE } from '../layout/overview.ts'
  import type { Direction } from '../state/api.ts'

  interface Props {
    direction: Direction
    /** null 是自動填滿視窗。 */
    height: number | null
    /** 量出畫面上實際的高度；自動時作為拉桿的起點。 */
    measure: () => number
    onchange: (height: number | null) => void
  }

  let { direction, height, measure, onchange }: Props = $props()

  let measured = $state(untrack(() => measure()))

  // 換方向或改回自動後，等畫面重新排好再量
  $effect(() => {
    void [direction, height === null]
    const frame = requestAnimationFrame(() => (measured = measure()))
    return () => cancelAnimationFrame(frame)
  })

  const range = $derived(HEIGHT_RANGE[direction])
  const shown = $derived(height ?? Math.min(range[1], Math.max(range[0], Math.round(measured))))
</script>

<div class="popup" data-popup role="group" aria-label={t('faderHeight')}>
  <div class="header"><span>{t('faderHeight')}</span><span>{shown} px</span></div>
  <input
    type="range"
    min={range[0]}
    max={range[1]}
    value={shown}
    aria-label={t('faderHeight')}
    oninput={(event) => onchange(event.currentTarget.valueAsNumber)}
  />
  <label>
    <input
      type="checkbox"
      checked={height === null}
      onchange={(event) => onchange(event.currentTarget.checked ? null : shown)}
    />
    {t('fillWindow')}
  </label>
</div>

<style>
  .popup {
    position: absolute;
    right: 10px;
    bottom: 49px;
    z-index: 15;
    width: min(300px, calc(100% - 20px));
    padding: 12px 14px;
    border: 1px solid var(--popup-line);
    border-radius: 9px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    font-size: 13px;
  }

  .header {
    display: flex;
    justify-content: space-between;
    margin-bottom: 6px;
  }

  input[type='range'] {
    display: block;
    width: 100%;
    min-height: 24px;
    padding: 0;
    border: 0;
    background: none;
    accent-color: var(--live);
  }

  label {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-top: 8px;
    cursor: pointer;
  }

  input[type='checkbox'] {
    width: 16px;
    height: 16px;
    min-height: 0;
    accent-color: var(--live);
  }
</style>

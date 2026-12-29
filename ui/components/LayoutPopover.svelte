<!-- 狀態列打開的面板：選排法、釘選、改選項與執行動作，以及選推桿樣式 -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { locale, t } from '../i18n/index.svelte.ts'
  import type { Action, Layout, OptionValue } from '../layout-plugins/api.ts'
  import { textOf } from '../layout/arranging.ts'
  import type { ReadyStyle } from '../style-plugins/api.ts'
  import LayoutChoices from './LayoutChoices.svelte'
  import LayoutOptions from './LayoutOptions.svelte'
  import StyleChoices from './StyleChoices.svelte'

  interface Props {
    layouts: readonly Layout[]
    /** 目前的排法；沒有排法可以用時是備用的，不在 `layouts` 裡。 */
    layout: Layout
    /** 已經補上預設值。 */
    options: Record<string, OptionValue>
    pinned: readonly string[]
    /** 提供目前的排法的插件。 */
    source: string | null
    /** 量出畫面上推桿的高度。 */
    measure: () => number
    onlayout: (id: string) => void
    onpin: (id: string) => void
    onoption: (key: string, value: OptionValue) => void
    /** 執行排法的動作。 */
    onaction: (action: Action) => void
    /** 編輯版面時才能重新開始排列。 */
    editing: boolean
    /** 可以選的推桿樣式；目前的排法不用時沒有。 */
    styles?: readonly ReadyStyle[]
    /** 全部推桿目前的樣式。 */
    style: string
    onstyle: (id: string) => void
    /** 開啟樣式的選項與預覽；沒有地方可以開時沒有。 */
    onstyleoptions?: () => void
  }

  let {
    layouts,
    layout,
    options,
    pinned,
    source,
    measure,
    onlayout,
    onpin,
    onoption,
    onaction,
    editing,
    styles,
    style,
    onstyle,
    onstyleoptions,
  }: Props = $props()

  let faderHeight = $state(untrack(() => measure()))

  // 換排法、方向或改回自動後，等畫面重新排好再量
  $effect(() => {
    void [layout, options]
    const frame = requestAnimationFrame(() => (faderHeight = measure()))
    return () => cancelAnimationFrame(frame)
  })

  const actions = $derived((layout.actions ?? []).filter(({ scope }) => scope === 'overview'))
  const canReset = $derived(editing && 'arrange' in layout && layout.edit?.reset)
</script>

<div class="popup scroll" data-popup role="group" aria-label={t('layoutsAndStyles')}>
  <div class="header">
    <span>{t('ability.layouts')}</span>
    {#if layouts.length > 0}<small>{t('pinHint')}</small>{/if}
  </div>
  {#if layouts.length === 0}
    <small>{t('noLayouts')}</small>
    <div class="options"><LayoutOptions {layout} {options} {faderHeight} {onoption} /></div>
  {:else}
    <LayoutChoices {layouts} {layout} {options} {pinned} {faderHeight} {onlayout} {onpin} {onoption} />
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
  {#if source}<small class="source">{t('layoutFrom', { plugin: source })}</small>{/if}
  {#if styles}
    <div class="section">
      <div class="header">
        <span>{t('faderStyle')}</span>
        {#if onstyleoptions}<button type="button" class="link" onclick={onstyleoptions}>{t('optionsAndPreview')} ›</button>{/if}
      </div>
      {#if styles.length === 0}
        <small>{t('noStyles')}</small>
      {:else}
        <StyleChoices label={t('faderStyle')} {styles} value={style} onchoose={onstyle} />
      {/if}
    </div>
  {/if}
</div>

<style>
  .popup {
    --segment-height: 28px;

    position: absolute;
    right: 10px;
    bottom: var(--above-bar);
    z-index: 15;
    width: min(300px, calc(100% - 20px));
    max-height: calc(100% - 90px);
    padding: 12px 14px;
    border: 1px solid var(--popup-line);
    border-radius: 9px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    font-size: 13px;
    overflow: hidden auto;
  }

  /* 浮動視窗的底色較亮，選中的也要跟著亮一點才看得出來 */
  .popup :global(.segmented button[aria-pressed='true']) {
    background: color-mix(in srgb, var(--text) 12%, transparent);
  }

  .header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 6px;
  }

  small {
    display: block;
    color: var(--dim);
    font-size: 12px;
  }

  .options {
    display: grid;
    gap: 10px;
    margin-top: 10px;
  }

  .actions {
    display: grid;
    gap: 6px;
    margin-top: 12px;
  }

  .source {
    margin-top: 10px;
  }

  .section {
    margin: 12px -14px 0;
    padding: 10px 14px 0;
    border-top: 1px solid var(--line);

    .header {
      align-items: center;
    }
  }

  .link {
    min-height: 24px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--dim);
    font-size: 12px;

    &:is(:hover, :focus-visible) {
      color: var(--text);
      text-decoration: underline;
    }
  }
</style>

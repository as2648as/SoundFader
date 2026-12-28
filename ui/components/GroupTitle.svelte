<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { GroupView } from '../state/view.ts'
  import { useMeters } from './context.ts'
  import GroupOptions from './GroupOptions.svelte'

  interface Props {
    group: GroupView
    soloButton: boolean
    onmenu: (x: number, y: number) => void
    ontoggle: () => void
  }

  let { group, soloButton, onmenu, ontoggle }: Props = $props()

  const board = useMeters()
  const { folded } = $derived(group)
  const faders = $derived(group.channels.filter((channel) => !channel.isMaster))
  const soloed = $derived(folded && soloButton && faders.some((fader) => fader.soloed))
  const action = $derived(t(folded ? 'unfoldGroup' : 'foldGroup'))
  const count = $derived(folded && faders.length > 0 ? faders.length : null)

  /** 看不到裡面的推桿時，改由箭頭表示過載。 */
  const overload = (element: HTMLElement) => board.overload(() => group.channels.map(({ id }) => id), element)

  function onclick(event: MouseEvent) {
    if (!(event.target as Element).closest('.options')) ontoggle()
  }
</script>

<!-- 點標題任何地方只是捷徑，鍵盤用箭頭操作 -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class={['group-title', { folded }]} {onclick}>
  <button
    type="button"
    class="arrow"
    aria-expanded={!folded}
    aria-label="{group.name}：{action}{count === null ? '' : ` (${t('foldedFaders', { count })})`}"
    title={action}
    {@attach folded && overload}
  >
    <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M4 2.5 8 6l-4 3.5" /></svg>
    {#if count !== null}<span>{count}</span>{/if}
  </button>
  <h3>
    <span title={group.name}>{group.shortName}</span>
    {#if group.summary}<small>{group.summary}</small>{/if}
  </h3>
  {#if soloed}<b title={t('solo')}>S</b>{/if}
  <GroupOptions {group} {onmenu} />
</div>

<style>
  /* 有沒有標籤都一樣高，並排的卡片才會對齊 */
  .group-title {
    --options-margin: 0;

    position: relative;
    display: flex;
    flex: none;
    align-items: center;
    justify-content: var(--align, center);
    gap: 8px;
    min-width: 0;
    height: 24px;
    margin-bottom: 6px;
    padding: 0 26px;
    cursor: pointer;

    &.folded {
      margin-bottom: 2px;
      padding: 0 38px;
    }

    &:hover .arrow,
    .arrow:focus-visible {
      background: var(--raise);
      color: var(--text);
    }
  }

  .arrow {
    position: absolute;
    left: 0;
    top: 0;
    display: flex;
    align-items: center;
    gap: 3px;
    min-width: 24px;
    height: 24px;
    min-height: 24px;
    padding: 0 5px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--dim);
    font-size: 12px;
    font-weight: 600;
  }

  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    rotate: 90deg;

    .folded & {
      rotate: none;
    }
  }

  .folded .arrow:global([data-overload]) {
    color: var(--hot);
  }

  b {
    flex: none;
    padding: 0 5px;
    border-radius: 4px;
    background: var(--solo);
    color: #241a02;
    font: 700 11px/16px sans-serif;
  }

  h3 {
    display: flex;
    flex: 0 1 auto;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
    margin: 0;
    font-size: 14px;
  }

  h3 > span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    flex: none;
    color: var(--dim);
    font-size: 11px;
    font-weight: 400;
    line-height: 14px;
    white-space: nowrap;
  }

  /* 放不下時先隱藏摘要，名稱與狀態比較重要；設定頁仍看得到完整資訊 */
  @container card (max-width: 360px) {
    .group-title:has(:global(.options)) small {
      display: none;
    }
  }

  @container card (max-width: 240px) {
    small {
      display: none;
    }
  }

  @container card (max-width: 290px) {
    .group-title,
    .group-title.folded {
      gap: 5px;
      padding-right: 0;
    }
  }

  @container card (max-width: 145px) {
    .group-title,
    .group-title.folded {
      padding-left: 18px;
      overflow: hidden;
    }

    .arrow {
      min-width: 14px;
      padding: 0 1px;

      > span {
        display: none;
      }
    }

    /* 多了獨奏的標籤，名稱會沒有空間 */
    .folded:has(> b) :global(.options) {
      display: none;
    }
  }

  @container card (max-width: 130px) {
    .group-title :global(.options button) {
      display: none;
    }
  }

  /* 再窄就只放得下名稱；標籤的內容在右鍵選單也看得到 */
  @container card (max-width: 80px) {
    .group-title :global(.options) {
      display: none;
    }
  }
</style>

<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { Direction } from '../layout-plugins/api.ts'
  import type { ChannelView, GroupView } from '../state/view.ts'
  import { useMeters } from './context.ts'
  import Dots from './edit/Dots.svelte'
  import GroupOptions from './GroupOptions.svelte'

  interface Props {
    group: GroupView
    /** 折疊或被排法藏起來，看不到的推桿。 */
    concealed: ChannelView[]
    /** 畫成折疊後的樣子；預設依群組的狀態。展開的群組在別的地方放一份時，這一份仍是折疊的樣子。 */
    folded?: boolean
    soloButton: boolean
    onmenu: (x: number, y: number) => void
    ontoggle: () => void
    /** 編輯版面時，總覽的排法支援哪些動作。 */
    edit?: {
      move?: { hint: string; grab: (event: PointerEvent) => void; onkeydown: (event: KeyboardEvent) => void }
      direction?: { current: Direction; turn: () => void }
    }
  }

  let { group, concealed, folded = group.folded, soloButton, onmenu, ontoggle, edit }: Props = $props()

  const board = useMeters()
  const { foldable } = $derived(group)
  const opened = $derived(!group.folded)
  const soloed = $derived(soloButton && concealed.some((fader) => fader.soloed))
  const action = $derived(t(opened ? 'foldGroup' : 'unfoldGroup'))
  const count = $derived(concealed.length > 0 ? concealed.length : null)
  const note = $derived(count === null ? '' : t(folded ? 'foldedFaders' : 'concealedCount', { count }))

  /** 看不到裡面的推桿時，改由箭頭表示過載。 */
  const overload = (element: HTMLElement) =>
    board.overload(() => (folded ? group.channels : concealed).map(({ id }) => id), element)

  function onclick(event: MouseEvent) {
    if (!(event.target as Element).closest('.options, [data-group-tool]')) ontoggle()
  }

  /** 標題的空白處和圓點都可以拖曳，其他按鈕維持原本的作用。 */
  function onpointerdown(event: PointerEvent) {
    const button = (event.target as Element).closest('button')
    if (!button || button.hasAttribute('data-group-grip')) edit?.move?.grab(event)
  }

  const DIRECTIONS = {
    vertical: 'M4 2v12M8 2v12M12 2v12M2.5 10h3M6.5 5h3M10.5 8h3',
    horizontal: 'M2 4h12M2 8h12M2 12h12M10 2.5v3M5 6.5v3M8 10.5v3',
  }
</script>

<!-- 點標題任何地方只是捷徑，鍵盤用箭頭操作 -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class={['group-title', { folded, opened, foldable, counted: count !== null, movable: edit?.move, turnable: edit?.direction }]} {onclick} {onpointerdown}>
  {#if foldable}
    <button
      type="button"
      class="arrow"
      aria-expanded={opened}
      aria-label="{group.name}：{action}{note && ` (${note})`}"
      title={folded || !note ? action : `${action} (${note})`}
      {@attach (folded || count !== null) && overload}
    >
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M4 2.5 8 6l-4 3.5" /></svg>
      {#if count !== null}<span>{count}</span>{/if}
    </button>
  {/if}
  {#if edit?.move}
    <button
      type="button"
      class="tool grip"
      data-group-tool
      data-group-grip
      title={edit.move.hint}
      aria-label="{group.name}：{edit.move.hint}"
      onkeydown={edit.move.onkeydown}
    >
      <Dots />
    </button>
  {/if}
  <h3>
    <span title={group.name}>{group.shortName}</span>
    {#if group.summary}<small>{group.summary}</small>{/if}
  </h3>
  {#if soloed}<b title={t('solo')}>S</b>{/if}
  <GroupOptions {group} {onmenu} />
  {#if edit?.direction}
    {const { current, turn } = $derived(edit.direction)}
    <button
      type="button"
      class="tool turn"
      data-group-tool
      title="{t('groupDirection')}：{t(current)}"
      aria-label="{group.name}：{t('groupDirection')} ({t(current)})"
      onclick={turn}
    >
      <svg class="picture" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={DIRECTIONS[current]} /></svg>
    </button>
  {/if}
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

    &.foldable {
      cursor: pointer;
    }

    &.folded {
      margin-bottom: var(--folded-title-margin, 2px);
    }

    &:is(.folded, .counted) {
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

  .tool {
    position: absolute;
    top: 0;
    display: grid;
    place-items: center;
    height: 24px;
    min-height: 24px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--dim);
    opacity: 0.75;

    &:is(:hover, :focus-visible) {
      color: var(--text);
      opacity: 1;
    }
  }

  .grip {
    left: 34px;
    width: 18px;
    cursor: grab;
  }

  .turn {
    right: 0;
    width: 26px;
  }

  .picture {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }

  .arrow svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    rotate: 90deg;

    .group-title:not(.opened) & {
      rotate: none;
    }
  }

  .arrow:global([data-overload]) {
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
    .group-title:is(.folded, .counted) {
      gap: 5px;
      padding-right: 0;
    }
  }

  /* 折疊又有獨奏的標籤時，名稱會沒有空間 */
  @container card (max-width: 190px) {
    .folded:has(> b) :global(.options button) {
      display: none;
    }
  }

  @container card (max-width: 145px) {
    .group-title,
    .group-title.folded {
      padding-left: 18px;
      overflow: hidden;
    }

    .group-title.counted:not(.folded, .movable) {
      padding-left: 28px;
      overflow: hidden;
    }

    .arrow {
      min-width: 14px;
      padding: 0 1px;

      .folded & > span {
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

  /* 編輯版面時讓出圓點與方向按鈕的位置，不受上面各種寬度影響 */
  .group-title.movable {
    padding-left: 54px;
    cursor: grab;
    touch-action: none;
  }

  .group-title.turnable {
    padding-right: 30px;
  }
</style>

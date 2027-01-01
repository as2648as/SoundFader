<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { Direction } from '../layout-plugins/api.ts'
  import type { ChannelView, GroupView } from '../state/view.ts'
  import { useMeters } from './context.ts'
  import Dots from './edit/Dots.svelte'
  import { watchTitle } from './fit.ts'
  import GroupOptions from './GroupOptions.svelte'
  import { masterIds } from './output.ts'

  interface Props {
    group: GroupView
    /** 折疊或被排法藏起來，看不到的推桿。 */
    concealed: ChannelView[]
    soloButton: boolean
    /** 開啟一個選項的清單。 */
    onmenu: (x: number, y: number, option: string) => void
    ontoggle: () => void
    /** 有寫時不能折疊，箭頭改成收起整個群組。 */
    onclose?: () => void
    /** 編輯版面時，總覽的排法支援哪些動作。 */
    edit?: {
      move?: { hint: string; grab: (event: PointerEvent) => void; onkeydown: (event: KeyboardEvent) => void }
      direction?: { current: Direction; turn: () => void }
    }
  }

  let { group, concealed, soloButton, onmenu, ontoggle, onclose, edit }: Props = $props()

  const board = useMeters()
  const { folded } = $derived(group)
  const foldable = $derived(group.foldable && !onclose)
  const opened = $derived(!group.folded)
  const soloed = $derived(soloButton && concealed.some((fader) => fader.soloed))
  const action = $derived(t(opened ? 'foldGroup' : 'unfoldGroup'))
  const count = $derived(concealed.length > 0 ? concealed.length : null)
  const note = $derived(count === null ? '' : t(folded ? 'foldedFaders' : 'concealedCount', { count }))

  /** 排法可以不顯示總輸出，所以有推桿收起來時，箭頭也表示總輸出過載。 */
  const overload = (element: HTMLElement) => board.overload(() => masterIds(group), element)

  function onclick(event: MouseEvent) {
    if (foldable && !(event.target as Element).closest('.options, [data-group-tool]')) ontoggle()
  }

  /** 會影響寬度的內容；改變時重新決定要收起什麼。 */
  const contents = $derived(JSON.stringify([group.shortName, group.badges, group.titleOptions, foldable, count, soloed, edit?.move !== undefined, edit?.direction !== undefined]))
  const fit = (title: HTMLElement) => {
    void contents
    return watchTitle(title)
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

<!--
  點標題任何地方只是捷徑，鍵盤用箭頭操作。
  放不下時依序收起推桿數量、標籤與選項的文字、選項、標籤，最後才縮短名稱；獨奏的標示不收。
-->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class={['group-title', { folded, opened, foldable, movable: edit?.move }]} {onclick} {onpointerdown} {@attach fit}>
  <div class="side">
    {#if onclose}
      <button type="button" class="arrow" title={t('closeGroup')} aria-label="{group.name}：{t('closeGroup')}" onclick={onclose}>
        <svg class="close" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 6h7" /></svg>
      </button>
    {:else if foldable}
      <button
        type="button"
        class="arrow"
        aria-expanded={opened}
        aria-label="{group.name}：{action}{note && ` (${note})`}"
        title={folded || !note ? action : `${action} (${note})`}
        {@attach (folded || count !== null) && overload}
      >
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M4 2.5 8 6l-4 3.5" /></svg>
        {#if count !== null}<span data-optional="4">{count}</span>{/if}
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
  </div>
  <h3 title={group.name}>{group.shortName}</h3>
  {#if soloed}<b title={t('solo')}>S</b>{/if}
  <GroupOptions {group} {onmenu} />
  <div class="side end">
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
</div>

<style>
  /* 有沒有標籤都一樣高，並排的卡片才會對齊 */
  .group-title {
    --options-margin: 0 0 0 8px;

    position: relative;
    display: flex;
    flex: none;
    align-items: center;
    min-width: 0;
    height: 24px;
    margin-bottom: 6px;
    overflow: hidden;

    &.foldable {
      cursor: pointer;
    }

    &.folded {
      margin-bottom: var(--folded-title-margin, 2px);
    }

    &:hover .arrow,
    .arrow:focus-visible {
      background: var(--raise);
      color: var(--text);
    }
  }

  /* 兩側平分剩下的空間，名稱才會置中；放不下時各自只留按鈕的大小 */
  .side {
    display: flex;
    flex: var(--before, 1) 0 0;
    align-items: center;
    min-width: min-content;

    > :last-child {
      margin-right: 8px;
    }

    &.end {
      flex-grow: var(--after, 1);
      justify-content: flex-end;

      > * {
        margin: 0 0 0 8px;
      }
    }
  }

  .arrow {
    display: flex;
    flex: none;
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
    display: grid;
    flex: none;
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
    width: 18px;
    cursor: grab;
  }

  .turn {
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

    &.close,
    .group-title:not(.opened) & {
      rotate: none;
    }
  }

  .arrow:global([data-overload]) {
    color: var(--hot);
  }

  b {
    flex: none;
    margin-left: 8px;
    padding: 0 5px;
    border-radius: 4px;
    background: var(--solo);
    color: #241a02;
    font: 700 11px/16px sans-serif;
  }

  h3 {
    flex: 0 1 auto;
    min-width: 0;
    margin: 0;
    font-size: 14px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .movable {
    cursor: grab;
    touch-action: none;
  }
</style>

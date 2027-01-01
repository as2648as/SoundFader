<!-- 只算位置的排法：各群組的卡片由主程式畫，位置由排法決定 -->
<script lang="ts">
  import { tick, untrack, type Snippet } from 'svelte'
  import { locale, t } from '../i18n/index.svelte.ts'
  import type { Fader, LayoutPlugin, OptionValue } from '../layout-plugins/api.ts'
  import { runLook, textOf, type ContentOf } from '../layout/arranging.ts'
  import { fadersOf, splitFaders } from '../layout/group-faders.ts'
  import { stripSize, type StripSize } from '../layout/group-size.ts'
  import { titleColumnWidth } from '../layout/titles.ts'
  import { shapeOf } from './fader/channel.ts'
  import { styleWith } from './fader/fallback.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { ChannelEvents, GroupView } from '../state/view.ts'
  import { GroupDrag } from './edit/group-drag.svelte.ts'
  import HiddenGroup from './edit/HiddenGroup.svelte'
  import GroupTitle from './GroupTitle.svelte'
  import OutputGroup from './OutputGroup.svelte'
  import { OverviewLayout } from './overview-layout.svelte.ts'
  import { alignVariables, fadeEdges } from './panel-layout.ts'
  import { textWidth } from './text-width.ts'

  interface Props {
    panel: Panel
    layout: LayoutPlugin
    /** 已經補上預設值的選項。 */
    options: Record<string, OptionValue>
    /** 要排哪些輸出。 */
    groups: readonly GroupView[]
    events: ChannelEvents
    /** 開啟輸出的一個選項的清單。 */
    onmenu: (groupId: string, x: number, y: number, option: string) => void
    /** 這種排法第一次排不出來，已經改用備援。 */
    onproblem: (layout: LayoutPlugin) => void
    /** 自訂按鈕區；排法宣告要自己放時才畫在這裡。 */
    pads?: Snippet
    /**
     * 有寫時是自己畫的排法裡的零件：標題的箭頭改成「收起」，推桿由那種排法決定要不要顯示，
     * 所以不挑選推桿，也不接收排法的動作。
     */
    onclose?: (groupId: string) => void
  }

  let { panel, layout: plugin, options, groups, events, onmenu, onproblem, pads, onclose }: Props = $props()

  /** 操作推桿時，每隔這麼久看一次停下來了沒有。 */
  const STILL_MS = 300
  /** 按鈕區再窄，8 欄的按鈕就看不清楚。 */
  const PADS_WIDTH = 300
  /** 標題除了名稱：箭頭與推桿數量、間距，以及每個標籤或選項的圖示。 */
  const TITLE = { others: 52, option: 30 }
  /** 編輯版面時，橫向的每一列前面多了把手。 */
  const GRIP = 18
  /** 量文字的誤差，避免只差 1px 就被當成放不下。 */
  const SPARE = 3

  const { editor } = $derived(panel)
  const settings = $derived(panel.settings)
  const look = $derived.by(() => {
    const { look, problem } = runLook(plugin, options)
    if (problem) console.warn(`排法 ${plugin.id} 沒有決定推桿怎麼畫`, problem)
    return look
  })
  const aligned = $derived(alignVariables(look.form === 'rows' ? 'center' : look.align))
  /** 固定的推桿高度，以及直向推桿的寬度；null 是依空間調整。 */
  const fixed = $derived({
    strips: look.form === 'strips' ? look.faderHeight : null,
    rows: look.form === 'rows' ? look.faderHeight : null,
    width: look.faderWidth,
  })

  let cards: HTMLElement
  let padsBox = $state<HTMLElement>()
  const uid = $props.id()
  const layout = new OverviewLayout(
    () => ({
      plugin,
      options,
      form: look.form,
      shared: panel.layoutShared,
      contentOf,
      groups: groups.map((group) => ({
        id: group.id,
        hidden: group.hidden,
        folded: group.folded,
        foldable: group.foldable,
        faders: steadyFaders(group),
        data: group.layoutData,
      })),
      padsSize: () => {
        const area = padsBox?.firstElementChild as HTMLElement | null | undefined
        return area ? { width: PADS_WIDTH, height: area.offsetHeight } : null
      },
    }),
    {
      problem: (failed) => onproblem(failed),
      picked: (picked) => {
        if (!onclose) panel.picked = picked
      },
    },
  )
  /** 編輯時可以用的動作；排法標示不能移動與縮放時，其他的仍可使用。 */
  const edit = $derived.by(() => {
    const all = editor.active ? (plugin.edit ?? {}) : {}
    return layout.locked ? { ...all, move: undefined, resize: false } : all
  })
  const drag = new GroupDrag({
    editor: () => editor,
    placed: () => layout.placed,
    settle: () => layout.update(cards, true),
  })

  const pickedOf = (id: string) => (onclose ? undefined : panel.picked[id])

  /** 橫向的名稱欄每一列都一樣寬，依最長的名稱；算法和 panel-layout.ts 量到之後相同。 */
  const titleWidth = $derived.by(() => {
    const titled = groups.flatMap((group) => {
      const { shown, masterOnly } = splitFaders(group, pickedOf(group.id))
      return masterOnly ? [] : shown
    })
    const sizes = titled.map(({ title, titleStyle, isMaster }) => ({
      hasIcon: titleStyle !== 'text',
      textWidth: titleStyle === 'icon' ? 0 : textWidth(title, isMaster ? 700 : 600),
    }))
    return titleColumnWidth(sizes, false) + (sizes.some((size) => size.textWidth > 0) ? SPARE : 0)
  })

  const contentOf: ContentOf = (id, picked, folded) => {
    const { channels, shortName, badges, titleOptions } = groups.find((group) => group.id === id)!
    const { shown, masterOnly } = splitFaders({ folded, channels }, picked)
    const grip = editor.active && !masterOnly ? GRIP : 0
    const sizeOf = (channel: (typeof shown)[number]): StripSize => ({ width, ...situation }) => {
      const shape = { ...situation, titleWidth: situation.horizontal ? titleWidth : 0, soloSpace: settings.soloButton }
      const { min, natural } = stripSize(styleWith(channel.style, 'full').full.size, shapeOf(channel, shape), width)
      return situation.horizontal ? { min, natural: [natural[0] + grip, natural[1]] } : { min, natural }
    }
    return {
      masterOnly,
      strips: shown.map(sizeOf),
      titleWidth: TITLE.others + textWidth(shortName, 700) + TITLE.option * (badges.length + titleOptions.length),
      fixed: { vertical: fixed.strips, horizontal: fixed.rows, width: fixed.width },
    }
  }

  /** 正在拖曳音量的推桿；滑鼠可能已經離開它。 */
  const held = new Set<string>()
  const channelEvents: ChannelEvents = $derived({
    ...events,
    hold: (id, isHeld) => {
      if (isHeld) held.add(id)
      else held.delete(id)
      events.hold(id, isHeld)
    },
  })
  /** 正在拖曳、輸入數值，或滑鼠停在推桿上。 */
  const isOperating = () =>
    held.size > 0 ||
    events.move!.id !== null ||
    drag.active !== null ||
    editor.order !== null ||
    cards.querySelector('.slot:hover, .slot input:focus') !== null

  const faders = $derived(groups.flatMap(fadersOf))
  /** 轉成文字比較，音量改變時不變。 */
  const states = $derived(JSON.stringify(faders))
  /** 排法看到的推桿狀態。操作推桿時先不更新，避免操作到一半推桿跑掉；停下後才跟上。 */
  let steady = $state.raw<ReadonlyMap<string, Fader>>(new Map())
  const steadyFaders = (group: GroupView) => fadersOf(group).map((fader) => steady.get(fader.id) ?? fader)

  $effect(() => {
    void states
    const accept = () => (steady = new Map(untrack(() => faders).map((fader) => [fader.id, fader])))
    if (!untrack(isOperating)) {
      accept()
      return
    }
    const timer = setInterval(() => {
      if (isOperating()) return
      clearInterval(timer)
      accept()
    }, STILL_MS)
    return () => clearInterval(timer)
  })

  /** 推桿高度與寬度以外的選項。 */
  const moving = $derived((plugin.options ?? []).filter((option) => !('measure' in option)).map(({ id }) => options[id]))
  /** 排法自己放按鈕區時，有沒有東西要放。 */
  const hasPads = $derived(pads !== undefined && plugin.pads === 'own' && (panel.pads.length > 0 || editor.active))
  /** 會讓群組移到別的位置的內容；只有這些改變時才播放動畫，拉動視窗、推桿高度與寬度時不播。 */
  const arrangement = $derived(
    JSON.stringify([
      plugin.id,
      moving,
      panel.layoutShared,
      groups.map(({ id, folded, foldable, hidden, layoutData }) => [id, folded, foldable, hidden, layoutData]),
    ]),
  )
  /** 其他會影響排列的內容。轉成文字比較，音量改變時就不會重新排列。 */
  const shape = $derived(
    JSON.stringify([
      options,
      hasPads,
      settings.soloButton,
      editor.active,
      groups.map((group) => [
        group.shortName,
        group.badges.length,
        group.titleOptions,
        steadyFaders(group),
        group.channels.map(({ title, titleStyle, missing, style, styleOptions }) => [
          title,
          titleStyle,
          missing,
          style.id,
          styleOptions,
        ]),
      ]),
    ]),
  )

  function update(animated: boolean) {
    layout.update(cards, animated, drag.active?.kind === 'move' ? drag.active.id : undefined)
    drag.follow()
    fadeEdges(cards.parentElement!)
  }

  // 說明出現或消失後，內容的高度不同
  $effect(() => {
    void [editor.active, layout.locked]
    fadeEdges(cards.parentElement!)
  })

  let shown = ''
  // 畫面更新完才量得到新的大小
  $effect(() => {
    void [shape, locale.current]
    const next = arrangement
    void tick().then(() => {
      if (!cards) return
      update(next !== shown)
      shown = next
    })
  })

  function watchSize(element: HTMLElement) {
    const view = element.parentElement!
    let last = `${view.clientWidth} ${view.clientHeight}`
    const observer = new ResizeObserver(() => {
      const size = `${view.clientWidth} ${view.clientHeight}`
      if (size !== last) update(false)
      last = size
    })
    observer.observe(view)
    return () => observer.disconnect()
  }

  /** 按鈕區收合、換行或進入編輯時高度不同，要重新排列。 */
  function watchPads(box: HTMLElement) {
    const area = box.firstElementChild
    if (!area) return
    let last = area.clientHeight
    const observer = new ResizeObserver(() => {
      if (area.clientHeight !== last) update(false)
      last = area.clientHeight
    })
    observer.observe(area)
    return () => observer.disconnect()
  }

  /** 移動的說明；不能移動時是 null。 */
  const moveHint = $derived(
    edit.move === 'order' ? t('moveGroup') : edit.move === 'free' ? t(edit.resize ? 'placeAndResizeGroup' : 'placeGroup') : null,
  )

  /** 依排法支援的動作，決定標題可以做什麼。 */
  const titleEdit = ({ id, hidden }: GroupView, isVertical: boolean) =>
    hidden
      ? undefined
      : {
          move: moveHint === null ? undefined : {
            hint: moveHint,
            grab: (event: PointerEvent) => drag.grab(id, 'move', event),
            onkeydown: (event: KeyboardEvent) => drag.onkeydown(id, event),
          },
          direction: edit.direction
            ? {
                current: isVertical ? ('vertical' as const) : ('horizontal' as const),
                turn: () => drag.run({ kind: 'direction', id, direction: isVertical ? 'horizontal' : 'vertical' }),
              }
            : undefined,
        }

  // 選單與排法面板在別的地方，由面板轉過來
  $effect(() => {
    if (onclose) return
    panel.actOnLayout = drag.run
    return () => (panel.actOnLayout = null)
  })
</script>

{#if editor.active && layout.locked}
  <p class="locked" role="status" data-locked>{textOf(layout.locked, locale.current)}</p>
{/if}
<div
  class={['cards', { 'fixed-strips': fixed.strips !== null, 'auto-rows': fixed.rows === null, sorting: drag.active }]}
  data-cards
  style:--height={fixed.strips === null ? undefined : `${fixed.strips}px`}
  style:--align={aligned['--align']}
  style:--before={aligned['--before']}
  style:--after={aligned['--after']}
  bind:this={cards}
  {@attach watchSize}
>
  {#if editor.active && layout.guides}
    <div
      class="guides"
      data-guides
      style:--columns={layout.guides.columns}
      style:--row={`${layout.guides.rowHeight}px`}
    ></div>
  {/if}
  {#each layout.sections as { id, title, x, y, width, height }, index (id)}
    {const name = $derived(textOf(title, locale.current))}
    <div
      class="zone"
      data-section={id}
      style:left="{x}px"
      style:top="{y}px"
      style:width="{width}px"
      style:height="{height}px"
    >
      <h2 id="{uid}-{index}" title={name}>{name}</h2>
    </div>
  {/each}
  {#if layout.note}
    {const { text, x, y, width, height } = $derived(layout.note)}
    <p
      class="note"
      data-note
      style:left="{x}px"
      style:top="{y}px"
      style:width="{width}px"
      style:height="{height}px"
    >
      {textOf(text, locale.current)}
    </p>
  {/if}
  {#each groups as group (group.id)}
    {const { id, folded } = $derived(group)}
    {const { shown, concealed, masterOnly } = $derived(splitFaders(group, pickedOf(id)))}
    {const form = $derived(layout.forms[id] ?? look.form)}
    {const zone = $derived(layout.sections.findIndex(({ cards }) => cards.includes(id)))}
    <section
      class={['card', form, { hidden: group.hidden, dragging: drag.active?.kind === 'move' && drag.active.id === id }]}
      data-card={id}
      data-group={id}
      data-form={form}
      data-folded={folded ? '' : undefined}
      aria-label={group.name}
      aria-describedby={zone < 0 ? undefined : `${uid}-${zone}`}
      {@attach (card) => events.move!.target(card, () => id)}
    >
      {#if group.hidden}<HiddenGroup onshow={() => void editor.setHidden(group.id, false)} />{/if}
      <GroupTitle
        {group}
        {concealed}
        soloButton={settings.soloButton}
        onmenu={(...at) => onmenu(group.id, ...at)}
        ontoggle={() => panel.toggleFolded(id)}
        onclose={onclose && (() => onclose(id))}
        edit={editor.active ? titleEdit(group, form === 'strips') : undefined}
      />
      <div class="faders">
        <OutputGroup
          {group}
          channels={shown}
          direction={form === 'strips' ? 'vertical' : 'horizontal'}
          look={settings}
          events={channelEvents}
          place={!masterOnly ? 'group' : form === 'line' ? 'line' : 'folded'}
          fixed={form === 'strips' ? fixed.strips : fixed.rows}
          width={fixed.width}
        />
      </div>
      {#if edit.resize && !group.hidden}
        <span
          class="handle"
          data-resize
          title={t('resizeGroup')}
          role="presentation"
          onpointerdown={(event) => drag.grab(group.id, 'resize', event)}
        ></span>
      {/if}
    </section>
  {/each}
  {#if plugin.pads === 'own'}
    {const box = $derived(layout.pads)}
    {#key hasPads}
      <div
        class="pads scroll"
        data-pads-box
        style:left="{box?.x ?? 0}px"
        style:top="{box?.y ?? 0}px"
        style:width={box ? `${box.width}px` : '100%'}
        style:height={box ? `${box.height}px` : undefined}
        style:visibility={box ? undefined : 'hidden'}
        bind:this={padsBox}
        {@attach watchPads}
      >
        {@render pads?.()}
      </div>
    {/key}
  {/if}
  {#if drag.drop}
    {const { x, y, width, height } = $derived(drag.drop)}
    <div
      class="drop"
      data-drop
      style:left="{x}px"
      style:top="{y}px"
      style:width="{width}px"
      style:height="{height}px"
    ></div>
  {/if}
</div>

<style>
  /* 每張卡片的位置與大小由排法算出，見 overview-layout.svelte.ts */
  .cards {
    position: relative;
  }

  /* 從最上面開始排；比 MainView 讓內容垂直置中的規則優先 */
  div.cards {
    margin-block: 0 auto;
  }

  /* 在群組上面一起捲動，不影響排法可以用的區域 */
  p.locked {
    margin-block: 0 10px;
    padding: 6px 10px;
    border-radius: 7px;
    background: var(--raise);
    color: var(--dim);
    font-size: 12px;
    text-align: center;
  }

  .card {
    container: card / inline-size;
    position: absolute;
    display: flex;
    flex-direction: column;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--panel);

    &.hidden {
      border-style: dashed;

      > :global(:not(:first-child)) {
        opacity: 0.45;
      }
    }

    /* 外框移動時，內容維持最後的大小，超出的部分先不顯示 */
    &:global([data-gliding]) {
      overflow: clip;
    }
  }

  /* 寬度和外框裡面相同；外框移動時維持最後的寬度，推桿才不會因為外框經過某個寬度而改變 */
  .faders {
    container: card / inline-size;
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    min-height: 0;

    > :global(.group) {
      flex: 1 1 auto;
      min-height: 0;
    }
  }

  .card[data-folded] {
    padding-bottom: 6px;
  }

  /* 直向：推桿跟著卡片拉高，通常至少 150px；排法給的高度較矮時才縮短 */
  .strips {
    --fader-flex: 1 1 150px;
    --fader-min: 110px;
  }

  .fixed-strips .strips {
    --fader-flex: none;
    --fader-min: 0;
    --fader-height: var(--height);
  }

  /* 橫向：每一列平均分到多出來的高度；排法給的高度較矮時在卡片裡捲動 */
  .rows {
    /* 對齊只用在直向的推桿，橫向的標題固定置中 */
    --align: center;
    --before: 1;
    --after: 1;

    > .faders > :global(.group) {
      display: flex;
      flex-direction: column;
    }

    &:global([data-short]) > .faders > :global(.group) {
      overflow: hidden auto;
    }
  }

  /* 每一列都一起拉高，但不超過這個高度；樣式本來就比較高的不縮小 */
  .auto-rows .rows :global([data-row]) {
    max-height: max(76px, var(--natural-height));
  }

  /* 側欄的一行 */
  .card.line {
    --folded-title-margin: 0;

    padding: 5px 8px;
  }

  @container card (max-width: 145px) {
    .card[data-folded] {
      padding-inline: 4px;
    }
  }

  .dragging {
    z-index: 5;
    opacity: 0.9;
    box-shadow: 0 14px 34px rgb(0 0 0 / 0.67);
    pointer-events: none;
  }

  .sorting {
    cursor: grabbing;
  }

  .guides {
    position: absolute;
    inset: 0;
    /* 欄與列之間都隔著群組的間距，見 overview-layout.svelte.ts 的 GAP */
    --pitch: calc((100% + 10px) / var(--columns));

    background:
      linear-gradient(90deg, rgb(150 172 214 / 0.09) calc(100% - 10px), transparent 0) 0 0 /
      var(--pitch) calc(var(--row) + 10px);
    mask: linear-gradient(#000 var(--row), transparent 0) 0 0 / 100% calc(var(--row) + 10px);
    pointer-events: none;
  }

  /* 排法分的區塊；標題的高度和 arranging.ts 的 SECTION_TITLE 一致 */
  .zone {
    position: absolute;
    border: 1px solid var(--line);
    border-radius: 11px;
    background: rgb(150 172 214 / 0.05);

    > h2 {
      margin: 0;
      padding: 0 10px;
      color: var(--dim);
      font-size: 13px;
      font-weight: 600;
      line-height: 27px;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }

  .note {
    position: absolute;
    display: grid;
    /* 文字比區域還高時，從第一行開始顯示 */
    place-content: safe center;
    margin: 0;
    padding-inline: 10px;
    color: var(--dim);
    text-align: center;
    overflow: clip;
    overflow-wrap: anywhere;
    pointer-events: none;
  }

  /* 和群組的動畫一起移動，見 glide.ts */
  .cards:global([data-animated]) > .zone {
    transition: 200ms cubic-bezier(0.2, 0, 0, 1);
    transition-property: left, top, width, height;
  }

  .drop {
    position: absolute;
    z-index: 4;
    border: 2px solid var(--live);
    border-radius: 9px;
    background: color-mix(in srgb, var(--live) 18%, transparent);
    pointer-events: none;
  }

  .pads {
    position: absolute;
    overflow: hidden auto;

    > :global(*) {
      margin-top: 0;
    }

    &:not(:has(> *)) {
      display: none;
    }
  }

  .handle {
    position: absolute;
    right: 0;
    bottom: 0;
    z-index: 3;
    width: 22px;
    height: 22px;
    opacity: 0.7;
    cursor: nwse-resize;
    touch-action: none;

    &:hover {
      opacity: 1;
    }

    &::after {
      content: '';
      position: absolute;
      right: 5px;
      bottom: 5px;
      width: 8px;
      height: 8px;
      border: solid var(--text);
      border-width: 0 2px 2px 0;
    }
  }
</style>

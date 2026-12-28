<script lang="ts">
  import { tick } from 'svelte'
  import { locale, t } from '../i18n/index.svelte.ts'
  import { cardWidth } from '../layout/overview.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { ChannelEvents, OutputEvents } from '../state/view.ts'
  import EditPanel from './edit/EditPanel.svelte'
  import { FaderDrag } from './edit/fader-drag.svelte.ts'
  import HiddenGroup from './edit/HiddenGroup.svelte'
  import { OutputDrag } from './edit/output-drag.svelte.ts'
  import PadEditor from './edit/PadEditor.svelte'
  import GroupOptions from './GroupOptions.svelte'
  import GroupTitle from './GroupTitle.svelte'
  import OutputGroup from './OutputGroup.svelte'
  import OutputNav from './OutputNav.svelte'
  import PadArea from './PadArea.svelte'
  import { fadeEdges, fillRows, fitTitles, packCards, unpackCards } from './panel-layout.ts'
  import { watchPanning } from './panning.ts'

  interface Props {
    panel: Panel
    menuPad: string | null
    /** 選擇列是否展開全部輸出。 */
    outputsOpen: boolean
    onoutputs: (open: boolean) => void
    onchannelmenu: (channelId: string, x: number, y: number) => void
    onpadmenu: (padId: string, anchor: HTMLElement) => void
  }

  let { panel, menuPad, outputsOpen, onoutputs, onchannelmenu, onpadmenu }: Props = $props()

  const { editor } = $derived(panel)
  const drag = new FaderDrag(() => editor)
  const outputDrag = new OutputDrag(() => editor)

  const settings = $derived(panel.settings)
  const single = $derived(settings.view === 'single')
  const direction = $derived(settings.directions[settings.view])
  const group = $derived(panel.selectedGroup)
  const events: ChannelEvents = $derived({
    hold: panel.hold,
    level: panel.setLevel,
    mute: panel.setMute,
    solo: panel.setSolo,
    menu: onchannelmenu,
    edit: editor.active
      ? {
          selected: editor.selection?.kind === 'channel' ? editor.selection.id : null,
          dragging: drag.dragging,
          select: (id) => editor.toggleChannel(id),
          show: (id) => void editor.setHidden(id, false),
          grab: drag.grab,
          nudge: drag.nudge,
        }
      : undefined,
  })
  const outputEvents: OutputEvents = $derived({
    select: (id) => panel.selectGroup(id),
    menu: onchannelmenu,
    edit: editor.active
      ? { dragging: outputDrag.dragging, grab: outputDrag.grab, nudge: outputDrag.nudge }
      : undefined,
  })
  const fills = $derived(single && direction === 'vertical')

  /** 內容或大小改變時重新量測；Svelte 更新完畫面後才量得到新的大小。 */
  function arrange(view: HTMLElement) {
    void [shape, locale.current]
    const update = () => {
      unpackCards(view)
      fitTitles(view)
      fillRows(view)
      packCards(view)
      fadeEdges(view)
    }
    const observer = new ResizeObserver(update)
    observer.observe(view)
    tick().then(update)
    return () => observer.disconnect()
  }

  const height = $derived(single ? null : settings.heights[direction])
  const stripKinds = $derived(
    panel.groups
      .filter(({ folded }) => !folded)
      .map(({ channels }) =>
        channels.map(({ isMaster, titleStyle }) => ({ isMaster, iconOnly: titleStyle === 'icon' })),
      ),
  )
  const minCard = $derived(cardWidth(stripKinds, direction))
  const columns = $derived(
    settings.columns === null ? undefined : `repeat(${settings.columns}, minmax(0, 1fr))`,
  )

  /** 會影響版面的內容，轉成文字比較；音量改變時不需要重新量測。 */
  const shape = $derived(
    JSON.stringify([
      settings.view,
      direction,
      settings.columns,
      settings.heights,
      settings.faderStyle,
      settings.soloButton,
      editor.active,
      (single ? [group] : panel.groups).map(
        (g) => g && [g.name, g.hidden, g.folded, g.titleOptions, g.channels.map((c) => [c.title, c.titleStyle, c.missing])],
      ),
    ]),
  )

  function oncontextmenu(event: MouseEvent) {
    const channel = (event.target as Element).closest<HTMLElement>('[data-channel], [data-group]')
    if (!channel) return
    event.preventDefault()
    const box = channel.getBoundingClientRect()
    // 用鍵盤開啟時沒有滑鼠位置
    onchannelmenu(
      channel.dataset.channel ?? channel.dataset.group!,
      event.clientX || box.left + 20,
      event.clientY || box.top + 40,
    )
  }
</script>

<OutputNav
  groups={panel.groups}
  selected={single && group ? group.id : null}
  position={settings.outputPosition}
  wantedWidth={settings.outputListWidth}
  showEngineInfo={settings.engineInfo === 'group'}
  events={outputEvents}
  onresize={(outputListWidth) => panel.updateSettings({ outputListWidth })}
  open={outputsOpen}
  onopen={onoutputs}
>
  <div class="content">
    <main class={['scroll', { open: editor.selection }]} {@attach watchPanning}>
      {#if single && group?.hidden}<HiddenGroup onshow={() => void editor.setHidden(group.id, false)} />{/if}
      {#if single && group}<GroupOptions {group} onmenu={(x, y) => onchannelmenu(group.id, x, y)} />{/if}
      <div class={['frame', { fills }]}>
        <!-- 右鍵只是名稱選單的捷徑，鍵盤可以從名稱開啟同一個選單 -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class={['view scroll', direction, { fixed: height !== null }]}
          data-height={height === null ? 'auto' : 'fixed'}
          style:--height={height === null ? undefined : `${height}px`}
          style:--align={{ left: 'flex-start', center: 'center', right: 'flex-end' }[settings.align]}
          data-mode={settings.view}
          {oncontextmenu}
          onscroll={(event) => fadeEdges(event.currentTarget)}
          {@attach arrange}
        >
          {#if !group}
            <div class="empty">
              <span>{t('allHidden')}</span>
              <button type="button" onclick={() => editor.enter()}>{t('editLayout')}</button>
            </div>
          {:else if single}
            <OutputGroup {group} {direction} look={settings} effects={settings.effects} {events} compact={false} />
          {:else}
            <div
              class="cards"
              data-cards
              style:--card="{minCard}px"
              style:grid-template-columns={columns}
            >
              {#each panel.groups as shown (shown.id)}
                <section
                  class={['card', { hidden: shown.hidden }]}
                  data-group={shown.id}
                  data-folded={shown.folded ? '' : undefined}
                  aria-label={shown.name}
                >
                  {#if shown.hidden}<HiddenGroup onshow={() => void editor.setHidden(shown.id, false)} />{/if}
                  <GroupTitle
                    group={shown}
                    showEngineInfo={settings.engineInfo === 'group'}
                    soloButton={settings.soloButton}
                    onmenu={(x, y) => onchannelmenu(shown.id, x, y)}
                    ontoggle={() => panel.setFolded([shown.id], !shown.folded)}
                  />
                  <OutputGroup
                    group={shown}
                    {direction}
                    look={settings}
                    effects={settings.effects}
                    {events}
                    compact
                    folded={shown.folded}
                  />
                </section>
              {/each}
            </div>
          {/if}
        </div>
      </div>
      {#if panel.pads.length > 0 || editor.active}
        {#snippet padEditor()}<PadEditor {editor} pads={panel.pads} />{/snippet}
        <PadArea
          pads={panel.pads}
          open={settings.padsOpen}
          {menuPad}
          ontoggle={() => {
            if (settings.padsOpen) editor.padsClosed()
            panel.updateSettings({ padsOpen: !settings.padsOpen })
          }}
          onpress={(id) => panel.pressPad(id)}
          onrelease={(id) => panel.releasePad(id)}
          onmenu={onpadmenu}
          editor={editor.active ? padEditor : undefined}
        />
      {/if}
    </main>
    {#if editor.selection}<EditPanel {editor} selection={editor.selection} />{/if}
  </div>
</OutputNav>

<style>
  /* 裡面的元件只看這裡的寬度，不看整個面板，旁邊才放得下其他東西 */
  .content {
    container: content / inline-size;
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  main {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 10px;
    overflow: hidden auto;
  }

  .frame {
    position: relative;
    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    min-height: 218px;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: rgb(0 0 0 / 0.18);
    overflow: hidden;

    &.fills {
      min-height: 288px;
    }
  }

  /* 標題有選項時多佔一行，推桿讓出同樣的高度，最小的視窗才不用捲動 */
  main:has(> :global(.options)) .fills {
    --fader-flex: 1 1 68px;
    --fader-min: 68px;

    min-height: 255px;
  }

  /* 捲軸放進外框右側的內距；空間固定保留，出現與否都不會讓推桿左右跳動 */
  .view {
    --fade-top: 0px;
    --fade-bottom: 0px;

    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    min-height: 0;
    margin-right: -8px;
    overflow: hidden auto;
    scrollbar-gutter: stable;
    mask-image: linear-gradient(
      transparent,
      #000 var(--fade-top),
      #000 calc(100% - var(--fade-bottom)),
      transparent
    );

    &:global([data-more-above]) {
      --fade-top: 18px;
    }

    &:global([data-more-below]) {
      --fade-bottom: 18px;
    }

    > :global(*) {
      flex: none;
      width: 100%;
      margin-block: auto;
    }
  }

  .fills .view > :global(*) {
    height: 100%;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(var(--card), 100%), 1fr));
    gap: 10px;
  }

  .card {
    container: card / inline-size;
    min-width: 0;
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
  }

  /* 直向且自動高度：卡片填滿視窗，推桿至少 150px，空間不足才捲動 */
  .vertical:not(.fixed) {
    .cards {
      flex: 1 0 auto;
      grid-auto-rows: minmax(max-content, 1fr);
    }

    .card {
      --fader-flex: 1 0 150px;
      --fader-min: 0;

      display: flex;
      flex-direction: column;

      > :global([data-two-lines]),
      > :global(.group) {
        flex: 1 0 auto;
      }
    }
  }

  .card[data-folded] {
    padding-bottom: 6px;
  }

  /* 有群組折疊時由 packCards 排列，不再拉高卡片填滿視窗 */
  .view .cards:global([data-packed]) {
    flex: none;
    grid-auto-flow: row dense;
    grid-auto-rows: 2px;
    row-gap: 0;
    align-items: start;
  }

  @container card (max-width: 145px) {
    .card[data-folded] {
      padding-inline: 4px;
    }
  }

  .vertical.fixed .card {
    --fader-flex: none;
    --fader-min: 0;
    --fader-height: var(--height);
  }

  .horizontal.fixed .card {
    --row-height: var(--height);
    --master-row-height: calc(var(--height) + 10px);
  }

  .empty {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 12px;
    min-height: 180px;
    color: var(--dim);
  }

  @container content (max-width: 500px) {
    .frame {
      padding: 6px;
    }
  }

  /* 側欄的寬度 */
  @container content (min-width: 640.01px) {
    .open {
      margin-right: 250px;
    }
  }
</style>

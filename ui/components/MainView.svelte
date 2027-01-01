<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { Layout } from '../layout-plugins/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import { useFaderMove } from './context.ts'
  import EditPanel from './edit/EditPanel.svelte'
  import { SIZES, sidebarWidth } from '../layout/sizes.ts'
  import Overview from './Overview.svelte'
  import { fadeEdges } from './panel-layout.ts'
  import SizeEdge from './SizeEdge.svelte'
  import { menuFromEvent, ViewEvents, type Popups } from './view/events.svelte.ts'
  import PadsPart from './view/parts/PadsPart.svelte'
  import ViewStage from './view/ViewStage.svelte'

  interface Props {
    panel: Panel
    popups: Popups
    /** 排法沒有自己放時，在下方放自訂按鈕區。 */
    hasPads?: boolean
  }

  let { panel, popups, hasPads = true }: Props = $props()

  const { editor } = $derived(panel)
  const layout = $derived(panel.look.layout)
  // 面板與浮動視窗在開啟時就決定，之後不會更換
  // svelte-ignore state_referenced_locally
  const events = new ViewEvents(panel, popups, useFaderMove())

  const onproblem = (layout: Layout) => (panel.failedLayout = layout)

  let region: HTMLElement
  let inspector = $state<HTMLElement>()
  /** 側欄實際的寬度。 */
  let width = $state<number>(SIZES.sidebar.min)

  /** 側欄只有一個，跟著排法移到它指定的地方；換排法時正在填的內容不會不見。 */
  function placeInspector(element: HTMLElement) {
    const placed = inspector!
    element.append(placed)
    return () => {
      if (placed.parentElement === element || !placed.isConnected) region.append(placed)
    }
  }
</script>

{#snippet pads()}<PadsPart ui={{ panel, popups }} />{/snippet}

<div class="region" data-region data-workspace style:--sidebar-width={sidebarWidth(panel.sizeOf('sidebar'))} bind:this={region}>
  {#if 'mount' in layout}
    <!-- 還在載入時先不要閃過別種排法。側欄先出現，排法才拿得到它 -->
    {#if !panel.look.layoutPending && inspector}
      {#key layout}
        <ViewStage {panel} view={layout} {events} {popups} {placeInspector} {onproblem} />
      {/key}
      {#if hasPads && layout.pads !== 'own'}<div class="pads">{@render pads()}</div>{/if}
    {/if}
  {:else}
    <main class="scroll">
      <div class="frame">
        <!-- 右鍵只是名稱選單的捷徑，鍵盤可以從名稱開啟同一個選單 -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="view scroll"
          data-fades
          oncontextmenu={menuFromEvent(popups.openChannelMenu)}
          onscroll={(event) => fadeEdges(event.currentTarget)}
        >
          {#if panel.groups.length === 0}
            <div class="empty">
              <span>{t('allHidden')}</span>
              <button type="button" onclick={() => popups.edit()}>{t('editLayout')}</button>
            </div>
          {:else if !panel.look.stylePending && !panel.look.layoutPending}
            <Overview {panel} {layout} options={panel.look.layoutOptions} groups={panel.groups} events={events.channels} onmenu={popups.openChannelMenu} {onproblem} {pads} />
          {/if}
        </div>
      </div>
      <!-- 沒有群組時不執行排法，按鈕區也由主程式放 -->
      {#if hasPads && (layout.pads !== 'own' || panel.groups.length === 0)}{@render pads()}{/if}
    </main>
  {/if}
  <div class="inspector" data-inspector bind:this={inspector}>
    {#if editor.selection}
      <EditPanel {editor} selection={editor.selection} bind:width />
      <div class="edge">
        <SizeEdge {panel} name="sidebar" value={width} grows="left" measure={() => inspector!.querySelector('aside')!.offsetWidth} />
      </div>
    {/if}
  </div>
</div>

<style>
  .region {
    flex: 1;
    min-height: 0;
  }

  /* 主畫面，或自己畫的排法指定的元素。裡面的元件只看這裡的寬度，旁邊才放得下其他東西 */
  :global([data-workspace]) {
    container: content / inline-size;
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  /* 側欄的外框由 Inspector 決定；窄視窗時排在最下面，寬視窗時其他內容讓出它的寬度 */
  .inspector {
    display: contents;
  }

  .edge {
    display: none;
  }

  @container content (min-width: 640.01px) {
    :global([data-workspace]:has(> [data-inspector] > aside) > :not([data-inspector])) {
      margin-right: var(--sidebar-width);
    }

    .edge {
      --edge-line: transparent;

      position: absolute;
      inset: 0 calc(var(--sidebar-width) - 1px) 0 auto;
      z-index: 3;
      display: flex;
    }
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

  .pads {
    flex: none;
    padding: 0 10px 10px;

    &:not(:has(> *)) {
      display: none;
    }
  }

  /* 窄視窗的側欄在下面，剩下的空間和排法平分，各自捲動 */
  @container content (max-width: 640px) {
    .region:has(> .inspector > :global(aside)) > .pads {
      flex: 1 1 0;
      min-height: 0;
      overflow: hidden auto;
    }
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
    background: var(--content);
    overflow: hidden;
  }

  /* 捲軸放進外框右側的內距；空間固定保留，出現與否都不會讓推桿左右跳動 */
  .view {
    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    min-height: 0;
    margin-right: -8px;
    overflow: hidden auto;
    scrollbar-gutter: stable;

    > :global(*) {
      flex: none;
      width: 100%;
      margin-block: auto;
    }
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

  /* 矮視窗：只縮小上下的間距，讓推桿與一列按鈕不用捲動 */
  @container panel (height < 520px) {
    main {
      padding-block: 6px;
    }

    .frame {
      min-height: 180px;
      padding-block: 4px;
    }
  }
</style>

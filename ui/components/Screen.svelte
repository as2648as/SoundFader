<!-- 主視窗與系統匣小面板共用的部分：輔助色、語言、從推桿與按鈕開啟的浮動視窗、拖曳中的名稱與提示 -->
<script lang="ts">
  import { untrack, type Snippet } from 'svelte'
  import { languageTag, locale, t } from '../i18n/index.svelte.ts'
  import { textOf } from '../layout/arranging.ts'
  import { placeMenu } from '../layout/popup.ts'
  import type { Jump } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import { CONFIRM_MS } from './confirming.svelte.ts'
  import ContextMenu from './ContextMenu.svelte'
  import { provideFaderMove, provideMeters } from './context.ts'
  import { FaderMove } from './fader-move.svelte.ts'
  import FloatingPanel from './FloatingPanel.svelte'
  import Notice from './Notice.svelte'
  import PadMenu from './PadMenu.svelte'
  import { highlightScrollbars } from './panel-layout.ts'
  import type { PopupState } from './popups.svelte.ts'
  import { HostStates, provideHostStates } from './view/host-states.svelte.ts'
  import { channelIn } from './view/state.ts'

  interface Props {
    panel: Panel
    popups: PopupState
    /** 正在把推桿拖到別的輸出。 */
    moving?: boolean
    root?: HTMLElement
    /** 從右鍵選單進入編輯。 */
    onedit: (id: string) => void
    /** 跳到看得到目標的畫面。 */
    onjump: (target: Jump) => void
    children: Snippet
  }

  let { panel, popups, moving = $bindable(false), root = $bindable(), onedit, onjump, children }: Props = $props()

  // 面板在開啟時就決定，之後不會更換
  // svelte-ignore state_referenced_locally
  const move = new FaderMove(panel, () => popups.close())
  // svelte-ignore state_referenced_locally
  provideMeters(panel.meters)
  // svelte-ignore state_referenced_locally
  provideHostStates(new HostStates(panel))
  provideFaderMove(move)

  const settings = $derived(panel.ready ? panel.settings : null)

  const popup = $derived(popups.current)
  const channelPopup = $derived(popup?.kind === 'channel' ? popup : null)
  const channelMenu = $derived(channelPopup && panel.menuFor(channelPopup.id, channelPopup.option))
  const padPopup = $derived(popup?.kind === 'pad' ? popup : null)
  const menuPad = $derived(padPopup && panel.pads.find((pad) => pad.id === padPopup.id))

  /** 放在輔助色上的文字，依亮度選深色或白色。 */
  const onAccent = $derived.by(() => {
    if (!settings) return undefined
    const [r, g, b] = [1, 3, 5].map((start) => parseInt(settings.accent.slice(start, start + 2), 16))
    return r * 0.299 + g * 0.587 + b * 0.114 > 130 ? '#0a1016' : '#fff'
  })

  $effect(() => {
    if (padPopup && !menuPad) untrack(() => popups.close())
  })

  const moved = $derived(move.id ? channelIn(panel, move.id) : undefined)
  $effect(() => {
    moving = moved !== undefined
  })

  /** 跟在滑鼠旁邊，不超出視窗。 */
  function follow(label: HTMLElement) {
    const { left, top } = root!.getBoundingClientRect()
    const place = placeMenu(
      move.at.x - left + 14,
      move.at.y - top + 16,
      { width: label.offsetWidth, height: label.offsetHeight },
      { width: root!.clientWidth, height: root!.clientHeight },
    )
    Object.assign(label.style, { left: `${place.left}px`, top: `${place.top}px` })
  }
</script>

<div
  class={['app', { moving: moved }]}
  lang={languageTag()}
  style:--live={settings?.accent}
  style:--on-live={onAccent}
  bind:this={root}
  {@attach highlightScrollbars}
>
  {@render children()}
  {#if settings}
    {#if channelPopup && channelMenu}
      {#key channelPopup}
        <ContextMenu
          menu={channelMenu}
          x={channelPopup.x}
          y={channelPopup.y}
          onchoose={(item) => panel.chooseMenuItem(channelPopup.id, item)}
          onedit={() => onedit(channelPopup.id)}
          {onjump}
          onclose={() => popups.close(true)}
        />
      {/key}
    {:else if padPopup && menuPad}
      <PadMenu
        pad={menuPad}
        anchor={padPopup.anchor}
        panel={padPopup.panel}
        onpress={(id, at) => void panel.pressPad(id, at)}
        onrelease={(id) => panel.releasePad(id)}
        onclose={() => popups.close(true)}
      />
    {:else if popup?.kind === 'panel'}
      {#key popup}
        <FloatingPanel label={popup.label} button={popup.button}><div {@attach popup.draw}></div></FloatingPanel>
      {/key}
    {/if}

    {#if moved}<div class="moved" data-moved {@attach follow}>{moved.title}</div>{/if}

    {#if panel.touring}
      <!-- 等結束後再說明 -->
    {:else if panel.waitingAgain !== null}
      <Notice
        text={t('pressAgainFor', { name: panel.waitingAgain })}
        lasts={CONFIRM_MS}
        onclose={() => (panel.waitingAgain = null)}
      />
    {:else if panel.editor.undoProblem}
      <Notice
        text={t(`undoStep.${panel.editor.undoProblem}`)}
        onclose={() => (panel.editor.undoProblem = null)}
      />
    {:else if panel.failedStyle}
      <Notice
        text={t('styleFailed', { name: textOf(panel.failedStyle.name, locale.current) })}
        onclose={() => (panel.failedStyle = null)}
      />
    {:else if panel.failedWidget}
      <Notice
        text={t('widgetFailed', { name: textOf(panel.failedWidget.name, locale.current) })}
        onclose={() => (panel.failedWidget = null)}
      />
    {:else if panel.failedLayout}
      <Notice
        text={t('layoutFailed', { name: textOf(panel.failedLayout.name, locale.current) })}
        onclose={() => (panel.failedLayout = null)}
      />
    {/if}
  {/if}
</div>

<style>
  /* 矮視窗的間距較小，所以各元件也要看得到高度 */
  .app {
    container: panel / size;
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    isolation: isolate;
    font-variant-numeric: tabular-nums;
    overflow: clip;
  }

  .moving,
  .moving :global(*) {
    cursor: grabbing !important;
  }

  .moved {
    position: absolute;
    z-index: 24;
    max-width: 220px;
    padding: 4px 10px;
    border: 1px solid var(--live);
    border-radius: 7px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
  }
</style>

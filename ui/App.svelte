<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte'
  import Backdrop from './components/Backdrop.svelte'
  import { CONFIRM_MS } from './components/confirming.svelte.ts'
  import ContextMenu from './components/ContextMenu.svelte'
  import { provideFaderMove, provideMeters } from './components/context.ts'
  import { dialogs } from './components/base/dialogs.svelte.ts'
  import EditTools from './components/edit/EditTools.svelte'
  import { FaderMove } from './components/fader-move.svelte.ts'
  import FloatingPanel from './components/FloatingPanel.svelte'
  import LayoutBar from './components/LayoutBar.svelte'
  import LayoutPopover from './components/LayoutPopover.svelte'
  import MainView from './components/MainView.svelte'
  import MessageCenter from './components/MessageCenter.svelte'
  import MessageToast from './components/MessageToast.svelte'
  import Notice from './components/Notice.svelte'
  import PadMenu from './components/PadMenu.svelte'
  import { flash, highlightScrollbars, measureHeight } from './components/panel-layout.ts'
  import StatusBar from './components/StatusBar.svelte'
  import StatusWidgets from './components/StatusWidgets.svelte'
  import TitleBar from './components/TitleBar.svelte'
  import { locale, t } from './i18n/index.svelte.ts'
  import Tour from './tour/Tour.svelte'
  import type { Popups } from './components/view/events.svelte.ts'
  import { HostStates, provideHostStates } from './components/view/host-states.svelte.ts'
  import { channelIn } from './components/view/state.ts'
  import WidgetMenu from './components/WidgetMenu.svelte'
  import type { Layout } from './layout-plugins/api.ts'
  import { textOf } from './layout/arranging.ts'
  import { LAYER_NAMES, layerColor, LAYERS } from './layout/layers.ts'
  import { placeMenu } from './layout/popup.ts'
  import SettingsView from './settings/SettingsView.svelte'
  import SetupView from './setup/SetupView.svelte'
  import type { Stage } from './shortcuts/features.ts'
  import { readKeyboard } from './shortcuts/keyboard.svelte.ts'
  import { isTyping } from './shortcuts/keys.ts'
  import { recording } from './shortcuts/recording.svelte.ts'
  import { Shortcuts } from './shortcuts/shortcuts.svelte.ts'
  import type { Jump } from './state/api.ts'
  import type { Panel } from './state/panel.svelte.ts'
  import type { Scenery } from './state/scenery.svelte.ts'

  interface Props {
    /** 還沒連到核心時沒有，只顯示標題列。 */
    panel?: Panel
    scenery: Scenery
    controls: {
      maximized: boolean
      minimize: () => void
      toggleMaximize: () => void
      close: () => void
    }
  }

  let { panel, scenery, controls }: Props = $props()

  type Popup =
    /** `option` 是只開啟這個選項的清單。 */
    | { kind: 'channel'; id: string; option?: string; x: number; y: number }
    | {
        kind: 'pad'
        id: string
        anchor: { left: number; top: number; width: number; height: number }
        panel: { width: number; height: number }
      }
    | { kind: 'layout' }
    | { kind: 'messages' }
    /** 放不下、收起來的小工具。 */
    | { kind: 'widgets' }
    | { kind: 'widgetMenu'; x: number }
    /** 插件畫的內容；`owner` 是開啟它的，`button` 是要開在哪個按鈕旁邊。 */
    | { kind: 'panel'; owner: HTMLElement; button: HTMLElement; label: string; draw: (element: HTMLElement) => () => void }

  // 面板在開啟時就決定，之後不會更換
  // svelte-ignore state_referenced_locally
  const move = panel && new FaderMove(panel, () => close())
  // svelte-ignore state_referenced_locally
  if (panel) {
    provideMeters(panel.meters)
    provideHostStates(new HostStates(panel))
    provideFaderMove(move!)
  }

  let root = $state<HTMLElement>()!
  /** 同時只開一個浮動視窗。 */
  let popup = $state.raw<Popup | null>(null)
  let inSettings = $state(false)
  /** 設定要停在哪一頁；從齒輪開啟時沒有。 */
  let settingsPage = $state<string>()
  /** 開啟設定前推桿的高度；設定頁看不到主畫面，要先量好。 */
  let faderHeight = $state<number>()
  /** 排不出來、已經改用備援的排法。 */
  let failedLayout = $state.raw<Layout | null>(null)
  /** 關閉後把焦點還給開啟它的元素。 */
  let opener: HTMLElement | null = null

  const settings = $derived(panel?.ready ? panel.settings : null)
  const language = $derived({ 'zh-TW': 'zh-Hant', 'zh-CN': 'zh-Hans', ja: 'ja', en: 'en' }[locale.current])

  const toast = $derived(popup?.kind === 'messages' ? null : panel?.toast)
  const channelPopup = $derived(popup?.kind === 'channel' ? popup : null)
  const channelMenu = $derived(channelPopup && panel?.menuFor(channelPopup.id, channelPopup.option))
  const padPopup = $derived(popup?.kind === 'pad' ? popup : null)
  const menuPad = $derived(padPopup && panel?.pads.find((pad) => pad.id === padPopup.id))

  // 各層的底色在根元素計算，所以寫在那裡；純色用樣式表裡的
  $effect(() => {
    const { dataset, style } = document.documentElement
    const layers = settings && settings.background.source !== 'solid' ? panel?.layers : undefined
    if (layers) dataset.layered = ''
    else delete dataset.layered
    for (const layer of LAYER_NAMES) {
      if (layers) style.setProperty(LAYERS[layer].variable, layerColor(layer, layers[layer]))
      else style.removeProperty(LAYERS[layer].variable)
    }
  })

  /** 放在輔助色上的文字，依亮度選深色或白色。 */
  const onAccent = $derived.by(() => {
    if (!settings) return undefined
    const [r, g, b] = [1, 3, 5].map((start) => parseInt(settings.accent.slice(start, start + 2), 16))
    return r * 0.299 + g * 0.587 + b * 0.114 > 130 ? '#0a1016' : '#fff'
  })

  // 完成第一次開啟後自動出現一次
  $effect(() => {
    if (panel && settings && panel.hasSeen('setup') && !panel.hasSeen('tour')) untrack(() => !panel?.touring && startTour())
  })

  function startTour() {
    close()
    inSettings = false
    panel?.startTour()
  }

  async function endTour() {
    close()
    panel?.endTour()
    await tick()
    root.querySelector<HTMLElement>('[data-tour=settings]')?.focus({ preventScroll: true })
  }

  function open(next: Popup) {
    // 教學只能操作圈住的目標
    if (panel?.touring) return
    const focused = document.activeElement as HTMLElement | null
    // 從浮動視窗裡開啟另一個時，原本的項目會消失，焦點要還給最初的元素
    if (!focused?.closest('[data-popup]')) opener = focused
    close()
    popup = next
    if (next.kind === 'messages') panel?.openMessages()
  }

  function close(restoreFocus = false) {
    if (!popup) return
    if (popup.kind === 'messages') panel?.closeMessages()
    if (popup.kind === 'pad') panel?.closePad(popup.id)
    popup = null
    if (restoreFocus) opener?.focus({ preventScroll: true })
  }

  function openChannelMenu(id: string, clientX: number, clientY: number, option?: string) {
    if (popup?.kind === 'channel' && popup.id === id && popup.option === option) return close()
    const box = root.getBoundingClientRect()
    open({ kind: 'channel', id, option, x: clientX - box.left, y: clientY - box.top })
  }

  const popups: Popups = {
    get menuPad() {
      return padPopup?.id ?? null
    },
    openChannelMenu,
    pressPad: (id, pad) => void pressPad(id, pad),
    get panelOwner() {
      return popup?.kind === 'panel' ? popup.owner : null
    },
    togglePanel(owner, label, draw) {
      if (popups.panelOwner === owner) return close()
      // 從「⋯」裡開啟時，清單會關閉，改開在「⋯」旁邊
      const button = owner.closest('[data-popup]') && opener ? opener : owner
      open({ kind: 'panel', owner, button, label, draw })
    },
    closePanel: (owner) => untrack(() => popups.panelOwner === owner && close()),
  }

  const moved = $derived(move?.id ? channelIn(panel!, move.id) : undefined)

  /** 跟在滑鼠旁邊，不超出視窗。 */
  function follow(label: HTMLElement) {
    const { left, top } = root.getBoundingClientRect()
    const place = placeMenu(
      move!.at.x - left + 14,
      move!.at.y - top + 16,
      { width: label.offsetWidth, height: label.offsetHeight },
      { width: root.clientWidth, height: root.clientHeight },
    )
    Object.assign(label.style, { left: `${place.left}px`, top: `${place.top}px` })
  }

  const toggleWidgets = () => (popup?.kind === 'widgets' ? close() : open({ kind: 'widgets' }))

  /** 狀態列的空白處也能按，所以由整列接收。 */
  function openWidgetMenu(event: MouseEvent) {
    if (panel!.widgets.length === 0) return
    event.preventDefault()
    open({ kind: 'widgetMenu', x: event.clientX - root.getBoundingClientRect().left })
  }

  /** 用快捷鍵按下時沒有 `pad`，要開啟選單才把按鈕露出來。 */
  async function pressPad(id: string, pad: HTMLElement | null) {
    const status = await panel!.pressPad(id)
    if (status !== 'menu') return status
    if (!pad) {
      panel!.reveal({ type: 'pad', id })
      await tick()
      pad = padElement(id)
      pad?.scrollIntoView({ block: 'nearest' })
    }
    // 等結果的時候按鈕可能已經移除，或已經進入編輯版面
    if (!pad?.isConnected || panel!.editor.active) {
      panel!.closePad(id)
      return status
    }
    const [box, { left, top, width, height }] = [root.getBoundingClientRect(), pad.getBoundingClientRect()]
    open({
      kind: 'pad',
      id,
      anchor: { left: left - box.left, top: top - box.top, width, height },
      panel: { width: root.clientWidth, height: root.clientHeight },
    })
    return status
  }

  // 看不到選單時，核心也不再等人選；自己畫的排法開啟的也算
  $effect(() => {
    if (inSettings || panel?.editor.active) untrack(closePadMenus)
  })
  $effect(() => {
    if (padPopup && !menuPad) untrack(close)
  })

  function closePadMenus() {
    if (popup?.kind === 'pad') close()
    panel?.closePads()
  }

  /** 點到浮動視窗以外的地方就關閉；能開啟浮動視窗的按鈕由它自己切換。 */
  function onpointerdown(event: PointerEvent) {
    if (!popup) return
    const target = event.target as Element
    if (target.closest('[data-popup], [aria-haspopup], [data-opens]')) return
    // 選排法時可以同時操作推桿，看到實際的大小
    if (popup.kind === 'layout' && target.closest('[data-region] [data-channel], [data-cards]')) return
    close()
  }

  /** 按著滑鼠，可能正在拖曳。 */
  let pressing = false

  /** 按下或換到別的欄位，就是另一個動作；按住不放仍是同一個。 */
  function startStep(event: Event) {
    if (event.type === 'pointerdown') pressing = true
    if (event instanceof KeyboardEvent && (event.repeat || isTyping(event.target))) return
    panel?.editor.startStep()
  }

  /** 按下就會執行的元素。 */
  const PRESSABLE = 'button, [role=button], [role=tab], [role^=menuitem]'

  /** 按住 Enter 或空白鍵不算連按，否則會跳過「再按一次確認」。 */
  function ignoreHeldKey(event: KeyboardEvent) {
    if (!event.repeat || (event.key !== 'Enter' && event.key !== ' ')) return
    if (!(event.target instanceof Element && event.target.matches(PRESSABLE))) return
    event.preventDefault()
    event.stopPropagation()
  }

  /** 退回上一步；原本的焦點消失時，移到還能操作的按鈕。 */
  async function undoStep() {
    if (!panel) return
    const focused = document.activeElement
    await panel.editor.undoStep()
    await arranged()
    if (!(focused instanceof HTMLElement) || focused === document.body) return
    const active = document.activeElement
    if (active && active !== document.body && !active.matches(':disabled')) return
    if (focused.isConnected && !focused.matches(':disabled')) focused.focus({ preventScroll: true })
    else root.querySelector<HTMLElement>('[data-undo]:enabled, [data-done]')?.focus({ preventScroll: true })
  }

  /** Esc 一次只關最上面的一層。 */
  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || event.defaultPrevented) return
    if (popup) close(true)
    else if (panel?.ready && panel.touring) void endTour()
    else if (inSettings) toggleSettings()
    else if (panel?.editor.selection) panel.editor.select(null)
    else panel?.editor.leave()
  }

  /** 編輯到一半也可以開設定，回來時照原本的樣子繼續。 */
  function toggleSettings() {
    if (!inSettings) return openSettings()
    close()
    inSettings = false
  }

  function openSettings(page?: string) {
    close()
    settingsPage = page
    faderHeight = measureHeight(root) || undefined
    inSettings = true
  }

  /** 展開折疊的群組後會重新排列，排好才知道要捲到哪裡。 */
  async function arranged() {
    await tick()
    await new Promise(requestAnimationFrame)
  }

  async function jump(target: Jump) {
    close()
    inSettings = false
    panel?.hideToast()
    panel?.reveal(target)
    // 自己畫的排法可能要先換頁
    const isRevealed = target.type === 'fader' && panel?.revealOnLayout?.(target.id)
    await arranged()
    // 等待時推桿可能已經移除，例如馬上復原
    if (show(target, 'nearest') || isRevealed || target.type !== 'fader' || !panel?.canReveal(target) || !panel.showFallback()) return
    // 備用的排法會折疊，原本的不一定會
    panel.reveal(target)
    await arranged()
    show(target, 'nearest')
  }

  /** 從右鍵選單進入編輯：切到所在的群組並標示它，側欄不會蓋住。 */
  async function edit(id: string) {
    close(true)
    panel?.editor.openChannel(id)
    await arranged()
    show({ type: 'fader', id }, 'center')
  }

  /** 找不到時回傳 false。 */
  function show({ type, id }: Jump, position: 'nearest' | 'center'): boolean {
    const name = CSS.escape(id)
    const element = root.querySelector<HTMLElement>(type === 'pad' ? `[data-pad=${name}]` : `[data-channel=${name}]`)
    if (!element?.checkVisibility()) return false
    // 群組還在移到新位置的途中時，量到的是原本的位置
    for (const animation of element.closest('.card')?.getAnimations() ?? []) animation.finish()
    // 底部面板打開時，主畫面可能比推桿矮，這時先露出名稱
    const isTall = element.offsetHeight > (element.closest('main, [data-region]')?.clientHeight ?? Infinity)
    element.scrollIntoView({ block: position === 'center' && isTall ? 'start' : position, inline: position })
    flash(element)
    return true
  }

  // ---- 快捷鍵 ----

  /** 看得到哪個畫面；null 是被對話框、選單或教學蓋住，這時不能在看不到的地方改音量或版面。 */
  const stage: Stage = $derived.by(() => {
    if (!settings || !panel?.hasSeen('setup') || panel.touring || dialogs.count > 0) return null
    // 選排法時可以同時操作推桿
    if (popup && popup.kind !== 'layout') return null
    return inSettings ? 'settings' : 'main'
  })

  function toggleEditing() {
    if (panel?.editor.active && !inSettings) return panel.editor.leave()
    close()
    inSettings = false
    panel?.editor.enter()
  }

  const padElement = (id: string) => root.querySelector<HTMLElement>(`[data-pad=${CSS.escape(id)}]`)

  // svelte-ignore state_referenced_locally
  const shortcuts = panel && new Shortcuts({
    panel,
    stage: () => stage,
    pointed: () => {
      const hovered = [...root.querySelectorAll<HTMLElement>('[data-fader]:hover')].at(-1)
      const id = (hovered ?? document.activeElement?.closest<HTMLElement>('[data-fader]'))?.dataset.fader
      return id === undefined ? undefined : channelIn(panel, id)
    },
    pressing: () => pressing,
    toggleEditing,
    toggleSettings,
    undoStep: () => void undoStep(),
    // 核心與插件不受影響
    reload: () => void panel.flush().finally(() => location.reload()),
    menuPad: () => padPopup?.id ?? null,
    pressPad: (id) => pressPad(id, null),
    showsPad: (id) => padElement(id)?.checkVisibility() === true,
  })
  $effect(() => shortcuts?.check())
  // svelte-ignore state_referenced_locally
  if (panel && shortcuts) panel.onshortcut = shortcuts.run
  onDestroy(() => {
    shortcuts?.releaseAll()
    if (panel) panel.onshortcut = null
  })
  void readKeyboard()
</script>

<svelte:document onvisibilitychange={() => document.hidden && shortcuts?.releaseAll()} />

<!-- 按下的按鈕消失後焦點會離開面板，所以 Esc 由整個視窗接收 -->
<svelte:window
  {onpointerdown}
  {onkeydown}
  onpointerdowncapture={startStep}
  onkeydowncapture={(event) => {
    ignoreHeldKey(event)
    startStep(event)
    if (!event.defaultPrevented && !recording.active) shortcuts?.onkeydown(event)
  }}
  onfocusout={startStep}
  onpointerup={() => (pressing = false)}
  onpointercancel={() => (pressing = false)}
  onpointermove={(event) => event.buttons === 0 && (pressing = false)}
  onkeyup={(event) => shortcuts?.onkeyup(event)}
  onfocus={() => void readKeyboard()}
  onblur={() => {
    shortcuts?.releaseAll()
    if (popup?.kind !== 'messages') close()
    panel?.closePads()
  }}
  onresize={() => popup?.kind === 'widgets' && close()}
/>

<div
  class={['app', { moving: moved }]}
  lang={language}
  style:--live={settings?.accent}
  style:--on-live={onAccent}
  bind:this={root}
  {@attach highlightScrollbars}
>
  {#if panel && settings}<Backdrop {scenery} background={settings.background} hasImage={panel.remembered.image !== null} />{/if}
  <TitleBar
    maximized={controls.maximized}
    pinned={settings ? settings.alwaysOnTop : null}
    onpin={(alwaysOnTop) => panel?.updateSettings({ alwaysOnTop })}
    onminimize={controls.minimize}
    ontogglemaximize={controls.toggleMaximize}
    onclose={controls.close}
  />
  {#if panel && settings}
    {#if !panel.hasSeen('setup')}
      <SetupView {panel} />
    {:else if inSettings}
      <SettingsView {panel} {scenery} page={settingsPage} {faderHeight} onback={toggleSettings} ontour={startTour} />
    {:else}
      <MainView {panel} {popups} onlayoutproblem={(layout) => (failedLayout = layout)} />
    {/if}
    {#snippet editTools()}
      <EditTools
        onadd={() => panel.editor.select({ kind: 'newFader' })}
        canUndo={panel.editor.canUndo}
        undoKeys={panel.snapshot.features.find(({ id }) => id === 'undo')?.keys}
        onundo={() => void undoStep()}
        ondone={() => panel.editor.leave()}
      />
    {/snippet}
    {#snippet layoutTools()}
      <LayoutBar
        layout={panel.layout}
        options={panel.layoutOptions}
        say={panel.say}
        layouts={panel.layouts}
        editing={panel.editor.active}
        open={popup?.kind === 'layout'}
        onoption={panel.setLayoutOption}
        onlayout={panel.chooseLayout}
        onaction={(action) => panel.actOnLayout?.(action)}
        onopen={() => (popup?.kind === 'layout' ? close() : open({ kind: 'layout' }))}
      />
    {/snippet}
    {#snippet widgets(tucked: readonly string[])}
      <StatusWidgets {panel} {popups} {tucked} listOpen={popup?.kind === 'widgets'} onlist={toggleWidgets} />
    {/snippet}
    <StatusBar
      lamps={panel.lamps}
      {widgets}
      listOpen={popup?.kind === 'widgets'}
      onmenu={openWidgetMenu}
      {inSettings}
      lampsOnly={!panel.hasSeen('setup')}
      unread={panel.unread.count}
      unreadWarning={panel.unread.warning}
      messagesOpen={popup?.kind === 'messages'}
      {layoutTools}
      onedit={toggleEditing}
      editTools={panel.editor.active && !inSettings ? editTools : undefined}
      onsettings={toggleSettings}
      onmessages={() => (popup?.kind === 'messages' ? close() : open({ kind: 'messages' }))}
    />

    {#if channelPopup && channelMenu}
      {#key channelPopup}
        <ContextMenu
          menu={channelMenu}
          x={channelPopup.x}
          y={channelPopup.y}
          onchoose={(item) => panel.chooseMenuItem(channelPopup.id, item)}
          onedit={() => edit(channelPopup.id)}
          onjump={jump}
          onclose={() => close(true)}
        />
      {/key}
    {:else if padPopup && menuPad}
      <PadMenu
        pad={menuPad}
        anchor={padPopup.anchor}
        panel={padPopup.panel}
        onpress={(id, at) => void panel.pressPad(id, at)}
        onrelease={(id) => panel.releasePad(id)}
        onclose={() => close(true)}
      />
    {:else if popup?.kind === 'layout'}
      <LayoutPopover
        layouts={panel.layouts}
        layout={panel.layout}
        fields={panel.layoutFields}
        options={panel.layoutOptions}
        say={panel.say}
        source={panel.layoutSource}
        measure={() => measureHeight(root)}
        onlayout={panel.chooseLayout}
        onoption={panel.setLayoutOption}
        onaction={(action) => panel.actOnLayout?.(action)}
        editing={panel.editor.active}
        styles={panel.usesStyles ? panel.styles : undefined}
        style={panel.style.id}
        onstyle={panel.chooseStyle}
        onstyleoptions={() => openSettings('stylesPage')}
      />
    {:else if popup?.kind === 'messages'}
      <MessageCenter
        messages={panel.messages}
        {language}
        onbutton={(message, button) => panel.pressMessageButton(message, button)}
        ondismiss={(message) => panel.dismissMessage(message)}
        onjump={jump}
        onclear={() => panel.clearMessages()}
      />
    {:else if popup?.kind === 'widgetMenu'}
      <WidgetMenu widgets={panel.widgets} x={popup.x} onshow={panel.setWidgetShown} />
    {:else if popup?.kind === 'panel'}
      {#key popup}
        <FloatingPanel label={popup.label} button={popup.button}><div {@attach popup.draw}></div></FloatingPanel>
      {/key}
    {/if}

    {#if moved}<div class="moved" data-moved {@attach follow}>{moved.title}</div>{/if}
    {#if panel.touring}<Tour {panel} {root} onend={() => void endTour()} />{/if}

    {#if panel.quiet}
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
    {:else if failedLayout}
      {const name = $derived(textOf(failedLayout.name, locale.current))}
      <Notice
        text={t('layoutFailed', { name })}
        onclose={() => (failedLayout = null)}
      />
    {/if}

    {#if toast}
      {#key toast.id}
        <MessageToast
          message={toast}
          {language}
          onbutton={(button) => panel.pressMessageButton(toast.id, button)}
          onjump={jump}
          onclose={() => panel.hideToast()}
        />
      {/key}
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

<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte'
  import Backdrop from './components/Backdrop.svelte'
  import { dialogs } from './components/base/dialogs.svelte.ts'
  import EditTools from './components/edit/EditTools.svelte'
  import { ignoreHeldKey } from './components/held-key.ts'
  import LayoutBar from './components/LayoutBar.svelte'
  import LayoutPopover from './components/LayoutPopover.svelte'
  import MainView from './components/MainView.svelte'
  import MessageCenter from './components/MessageCenter.svelte'
  import MessageToast from './components/MessageToast.svelte'
  import { measureFaders } from './components/panel-layout.ts'
  import { PopupState } from './components/popups.svelte.ts'
  import { reveal } from './components/reveal.ts'
  import Screen from './components/Screen.svelte'
  import StatusBar from './components/StatusBar.svelte'
  import StatusWidgets from './components/StatusWidgets.svelte'
  import TitleBar from './components/TitleBar.svelte'
  import { languageTag } from './i18n/index.svelte.ts'
  import Tour from './tour/Tour.svelte'
  import { channelIn } from './components/view/state.ts'
  import WidgetMenu from './components/WidgetMenu.svelte'
  import type { Measured } from './layout/arranging.ts'
  import { LAYER_NAMES, layerColor, LAYERS } from './layout/layers.ts'
  import SettingsView from './settings/SettingsView.svelte'
  import type { Stage } from './shortcuts/features.ts'
  import { readKeyboard } from './shortcuts/keyboard.svelte.ts'
  import { isTyping } from './shortcuts/keys.ts'
  import { recording } from './shortcuts/recording.svelte.ts'
  import { Shortcuts } from './shortcuts/shortcuts.svelte.ts'
  import type { Jump } from './state/api.ts'
  import type { Panel } from './state/panel.svelte.ts'
  import type { Scenery } from './state/scenery.svelte.ts'
  import type { FlyoutPreview, Opening } from './state/window.svelte.ts'

  interface Props {
    panel: Panel
    scenery: Scenery
    controls: FlyoutPreview & {
      maximized: boolean
      /** 從系統匣的小面板叫出視窗後要做的事；做了就清掉。 */
      opening: Opening | null
      minimize: () => void
      toggleMaximize: () => void
      close: () => void
    }
  }

  let { panel, scenery, controls = $bindable() }: Props = $props()

  // 面板在開啟時就決定，之後不會更換
  // svelte-ignore state_referenced_locally
  const popups = new PopupState({
    panel,
    root: () => root,
    edit: (id) => (id === undefined ? panel.editor.enter() : panel.editor.openChannel(id)),
  })

  let root = $state<HTMLElement>()!
  const popup = $derived(popups.current)
  let inSettings = $state(false)
  /** 設定要停在哪一頁；從齒輪開啟時沒有。 */
  let settingsPage = $state<string>()
  /** 開啟設定前推桿的大小；設定頁看不到主畫面，要先量好。 */
  let measured = $state.raw<Measured>({})

  const settings = $derived(panel.ready ? panel.settings : null)
  const toast = $derived(popup?.kind === 'messages' ? null : panel.toast)

  // 各層的底色在根元素計算，所以寫在那裡；純色用樣式表裡的
  $effect(() => {
    const { dataset, style } = document.documentElement
    const layers = settings && settings.background.source !== 'solid' ? settings.background.layers : undefined
    if (layers) dataset.layered = ''
    else delete dataset.layered
    for (const layer of LAYER_NAMES) {
      if (layers) style.setProperty(LAYERS[layer].variable, layerColor(layer, layers[layer]))
      else style.removeProperty(LAYERS[layer].variable)
    }
  })

  // 還沒看過時自動出現一次。剛開啟時插件還沒列出推桿，知道有什麼可以教才開始
  $effect(() => {
    if (settings && !panel.hasSeen('tour') && panel.isListed) untrack(() => !panel.touring && startTour())
  })

  function startTour() {
    popups.close()
    inSettings = false
    panel.startTour()
  }

  async function endTour() {
    popups.close()
    panel.endTour()
    await tick()
    root.querySelector<HTMLElement>('[data-tour=settings]')?.focus({ preventScroll: true })
  }

  /** 狀態列的空白處也能按，所以由整列接收。 */
  function openWidgetMenu(event: MouseEvent) {
    if (panel.widgets.length === 0) return
    event.preventDefault()
    popups.open({ kind: 'widgetMenu', x: event.clientX - root.getBoundingClientRect().left })
  }

  // 看不到選單時，核心也不再等人選；自己畫的排法開啟的也算
  $effect(() => {
    if (inSettings || panel.editor.active) untrack(() => popups.closePadMenus())
  })

  function onpointerdown(event: PointerEvent) {
    // 選排法時可以同時操作推桿，看到實際的大小
    if (popup?.kind === 'layout' && (event.target as Element).closest('[data-region] [data-channel], [data-cards]')) return
    popups.closeOutside(event)
  }

  /** 按著滑鼠，可能正在拖曳。 */
  let pressing = false

  /** 按下或換到別的欄位，就是另一個動作；按住不放仍是同一個。 */
  function startStep(event: Event) {
    if (event.type === 'pointerdown') pressing = true
    if (event instanceof KeyboardEvent && (event.repeat || isTyping(event.target))) return
    panel.editor.startStep()
  }

  /** 退回上一步；原本的焦點消失時，移到還能操作的按鈕。 */
  async function undoStep() {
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
    if (popup) popups.close(true)
    else if (panel.ready && panel.touring) void endTour()
    else if (controls.previewing) controls.preview(false)
    else if (inSettings) toggleSettings()
    else if (panel.editor.selection) panel.editor.select(null)
    else panel.editor.leave()
  }

  /** 編輯到一半也可以開設定，回來時照原本的樣子繼續。 */
  function toggleSettings() {
    if (!inSettings) return openSettings()
    popups.close()
    inSettings = false
  }

  function openSettings(page?: string) {
    popups.close()
    settingsPage = page
    measured = measureFaders(root)
    inSettings = true
  }

  /** 展開折疊的群組後會重新排列，排好才知道要捲到哪裡。 */
  async function arranged() {
    await tick()
    await new Promise(requestAnimationFrame)
  }

  async function jump(target: Jump) {
    popups.close()
    inSettings = false
    panel.hideToast()
    panel.reveal(target)
    // 自己畫的排法可能要先換頁
    const isRevealed = target.type === 'fader' && panel.revealOnLayout?.(target.id)
    await arranged()
    // 等待時推桿可能已經移除，例如馬上復原
    if (reveal(target, 'nearest') || isRevealed || target.type !== 'fader' || !panel.canReveal(target) || !panel.look.showFallback()) return
    // 備用的排法會折疊，原本的不一定會
    panel.reveal(target)
    await arranged()
    reveal(target, 'nearest')
  }

  /** 從右鍵選單進入編輯：切到所在的群組並標示它，側欄不會蓋住。 */
  async function edit(id: string) {
    popups.close(true)
    panel.editor.openChannel(id)
    await arranged()
    reveal({ type: id in panel.snapshot.faders ? 'fader' : 'group', id }, 'center')
  }

  // 要等資料，否則找不到推桿
  $effect(() => {
    const { opening } = controls
    if (!opening || !settings) return
    controls.opening = null
    untrack(() => {
      if (opening.type === 'jump') return void jump(opening.target)
      popups.close()
      inSettings = false
      if (opening.id === undefined) panel.editor.enter()
      else void edit(opening.id)
    })
  })

  // ---- 快捷鍵 ----

  /** 看得到哪個畫面；null 是被對話框、選單或教學蓋住，這時不能在看不到的地方改音量或版面。 */
  const stage: Stage = $derived.by(() => {
    if (!settings || panel.touring || dialogs.count > 0) return null
    // 選排法時可以同時操作推桿
    if (popup && popup.kind !== 'layout') return null
    return inSettings ? 'settings' : 'main'
  })

  function toggleEditing() {
    if (panel.editor.active && !inSettings) return panel.editor.leave()
    popups.close()
    inSettings = false
    panel.editor.enter()
  }

  // svelte-ignore state_referenced_locally
  const shortcuts = new Shortcuts({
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
    menuPad: () => popups.menuPad,
    pressPad: (id) => popups.pressPad(id, null),
    showsPad: (id) => popups.padElement(id)?.checkVisibility() === true,
  })
  $effect(() => shortcuts.check())
  // svelte-ignore state_referenced_locally
  panel.onshortcut = shortcuts.run
  onDestroy(() => {
    shortcuts.releaseAll()
    panel.onshortcut = null
  })
  void readKeyboard()
</script>

<svelte:document onvisibilitychange={() => document.hidden && shortcuts.releaseAll()} />

<!-- 按下的按鈕消失後焦點會離開面板，所以 Esc 由整個視窗接收 -->
<svelte:window
  {onpointerdown}
  {onkeydown}
  onpointerdowncapture={startStep}
  onkeydowncapture={(event) => {
    ignoreHeldKey(event)
    startStep(event)
    if (!event.defaultPrevented && !recording.active) shortcuts.onkeydown(event)
  }}
  onfocusout={startStep}
  onpointerup={() => (pressing = false)}
  onpointercancel={() => (pressing = false)}
  onpointermove={(event) => event.buttons === 0 && (pressing = false)}
  onkeyup={(event) => shortcuts.onkeyup(event)}
  onfocus={() => void readKeyboard()}
  onblur={() => {
    shortcuts.releaseAll()
    if (popup?.kind !== 'messages') popups.close()
    panel.closePads()
  }}
  onresize={() => popup?.kind === 'widgets' && popups.close()}
/>

<Screen {panel} {popups} bind:root onedit={edit} onjump={jump}>
  {#if settings}<Backdrop {scenery} background={settings.background} hasImage={panel.remembered.image !== null} />{/if}
  <TitleBar
    maximized={controls.maximized}
    pinned={settings ? settings.alwaysOnTop : null}
    onpin={(alwaysOnTop) => panel.updateSettings({ alwaysOnTop })}
    onminimize={controls.minimize}
    ontogglemaximize={controls.toggleMaximize}
    onclose={controls.close}
  />
  {#if settings}
    {#if inSettings}
      <SettingsView {panel} {scenery} page={settingsPage} {measured} preview={controls} onback={toggleSettings} ontour={startTour} />
    {:else}
      <MainView {panel} {popups} />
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
        layout={panel.look.layout}
        options={panel.look.layoutOptions}
        say={panel.say}
        layouts={panel.layouts}
        editing={panel.editor.active}
        open={popup?.kind === 'layout'}
        measure={() => measureFaders(root)}
        onpreview={panel.look.previewLayoutOption}
        onoption={panel.look.setLayoutOption}
        onlayout={panel.look.chooseLayout}
        onaction={(action) => panel.actOnLayout?.(action)}
        onopen={() => popups.toggle({ kind: 'layout' })}
      />
    {/snippet}
    {#snippet widgets(tucked: readonly string[])}
      <StatusWidgets {panel} {popups} {tucked} listOpen={popup?.kind === 'widgets'} onlist={() => popups.toggle({ kind: 'widgets' })} />
    {/snippet}
    <StatusBar
      lamps={panel.lamps}
      {widgets}
      listOpen={popup?.kind === 'widgets'}
      onmenu={openWidgetMenu}
      {inSettings}
      unread={panel.unread.count}
      unreadWarning={panel.unread.warning}
      messagesOpen={popup?.kind === 'messages'}
      {layoutTools}
      onedit={toggleEditing}
      editTools={panel.editor.active && !inSettings ? editTools : undefined}
      onsettings={toggleSettings}
      onmessages={() => popups.toggle({ kind: 'messages' })}
    />

    {#if popup?.kind === 'layout'}
      <LayoutPopover
        layouts={panel.layouts}
        layout={panel.look.layout}
        fields={panel.look.layoutFields}
        options={panel.look.layoutOptions}
        say={panel.say}
        source={panel.layoutSource}
        measure={() => measureFaders(root)}
        onlayout={panel.look.chooseLayout}
        onpreview={panel.look.previewLayoutOption}
        onoption={panel.look.setLayoutOption}
        onaction={(action) => panel.actOnLayout?.(action)}
        editing={panel.editor.active}
        styles={panel.look.usesStyles ? panel.styles : undefined}
        style={panel.look.style.id}
        onstyle={panel.look.chooseStyle}
        onstyleoptions={() => openSettings('stylesPage')}
      />
    {:else if popup?.kind === 'messages'}
      <MessageCenter
        messages={panel.messages}
        language={languageTag()}
        onbutton={(message, button) => panel.pressMessageButton(message, button)}
        ondismiss={(message) => panel.dismissMessage(message)}
        onjump={jump}
        onclear={() => panel.clearMessages()}
      />
    {:else if popup?.kind === 'widgetMenu'}
      <WidgetMenu widgets={panel.widgets} x={popup.x} onshow={panel.setWidgetShown} />
    {/if}

    {#if panel.touring}<Tour {panel} {root} onend={() => void endTour()} />{/if}

    {#if toast}
      {#key toast.id}
        <MessageToast
          message={toast}
          language={languageTag()}
          onbutton={(button) => panel.pressMessageButton(toast.id, button)}
          onjump={jump}
          onclose={() => panel.hideToast()}
        />
      {/key}
    {/if}
  {/if}
</Screen>

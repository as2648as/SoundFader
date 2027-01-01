<!--
  系統匣的小面板：上面是使用者選的排法，下面固定一列開啟主視窗。
  視窗一直是最大的高度，外框貼著圖示那一側；`controls.cover` 告訴主程式哪些範圍看得到，其他地方點得到後面的程式。
-->
<script lang="ts">
  import { ignoreHeldKey } from './components/held-key.ts'
  import Logo from './components/Logo.svelte'
  import MainView from './components/MainView.svelte'
  import { PopupState } from './components/popups.svelte.ts'
  import Screen from './components/Screen.svelte'
  import { t } from './i18n/index.svelte.ts'
  import type { Opening } from './state/window.svelte.ts'
  import type { Panel } from './state/panel.svelte.ts'

  interface Props {
    panel: Panel
    controls: {
      /** 圖示在螢幕的上半部，外框改成貼著上緣。 */
      readonly top: boolean
      /** 收起小面板並叫出主視窗。 */
      open: (opening?: Opening) => void
      close: () => void
      /** 看得到的高度 (px)，從貼著的那一側算起；null 是整個視窗。 */
      cover: (height: number | null) => void
    }
  }

  let { panel, controls }: Props = $props()

  let root = $state<HTMLElement>()!
  let moving = $state(false)
  /** 外框的高度。 */
  let height = $state(0)

  // 面板在開啟時就決定，之後不會更換
  // svelte-ignore state_referenced_locally
  const popups = new PopupState({ panel, root: () => root, edit: (id) => controls.open({ type: 'edit', id }) })

  const { layout } = $derived(panel.look)
  /** 沒有說明高度的排法填滿整個視窗。 */
  const fills = $derived(!('height' in layout && layout.height === 'content'))

  // 選單與拖曳中的名稱可能比外框高
  $effect(() => controls.cover(popups.current || moving ? null : height))

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || event.defaultPrevented) return
    if (popups.current) popups.close(true)
    else controls.close()
  }

  /** 打開後馬上可以用鍵盤調整第一支推桿。 */
  function onvisibilitychange() {
    if (!document.hidden) root.querySelector<HTMLElement>('[role=slider]')?.focus({ preventScroll: true })
  }
</script>

<svelte:document {onvisibilitychange} />
<svelte:window
  {onkeydown}
  onkeydowncapture={ignoreHeldKey}
  onpointerdown={(event) => popups.closeOutside(event)}
  onblur={() => {
    popups.close()
    panel.closePads()
  }}
/>

<Screen {panel} {popups} bind:root bind:moving onedit={(id) => controls.open({ type: 'edit', id })} onjump={(target) => controls.open({ type: 'jump', target })}>
  {#if panel.ready}
    <div class={['flyout', { fills, top: controls.top }]} data-flyout bind:offsetHeight={height}>
      <!-- 自訂按鈕在系統匣的右鍵選單；排法自己放的照常 -->
      <MainView {panel} {popups} hasPads={false} />
      <footer>
        <Logo />
        <button type="button" onclick={() => controls.open()}>{t('openMain')}</button>
      </footer>
    </div>
  {/if}
</Screen>

<style>
  .flyout {
    display: flex;
    flex-direction: column;
    max-height: 100%;
    margin-top: auto;
    border: 1px solid rgb(255 255 255 / 0.18);
    border-radius: 10px;
    background: var(--bg);
    overflow: clip;

    &.fills {
      height: 100%;
    }

    &.top {
      margin-block: 0 auto;
    }

    /* 依內容決定高度，放不下時由排法捲動 */
    &:not(.fills) > :global([data-region]) {
      flex: 0 1 auto;
    }
  }

  footer {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    min-height: 42px;
    padding: 5px 10px 5px 14px;
    border-top: 1px solid var(--line);
    font-size: 13px;
  }
</style>

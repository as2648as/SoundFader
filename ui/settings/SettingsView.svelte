<script lang="ts">
  import { tick, type Component } from 'svelte'
  import LampDot from '../components/LampDot.svelte'
  import { fadeEdges } from '../components/panel-layout.ts'
  import { t, type MessageKey } from '../i18n/index.svelte.ts'
  import type { Measured } from '../layout/arranging.ts'
  import { hasDevice, type Plugin } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'
  import type { LampView } from '../state/view.ts'
  import type { FlyoutPreview } from '../state/window.svelte.ts'
  import { abilitiesOf } from './abilities.ts'
  import About from './About.svelte'
  import AddPlugin from './AddPlugin.svelte'
  import AiAccess from './AiAccess.svelte'
  import Appearance from './Appearance.svelte'
  import FlyoutPage from './FlyoutPage.svelte'
  import General from './General.svelte'
  import LayoutsPage from './LayoutsPage.svelte'
  import Icon from './parts/Icon.svelte'
  import type { SettingIcon } from './parts/icons.ts'
  import PluginPage from './PluginPage.svelte'
  import Shortcuts from './Shortcuts.svelte'
  import StylesPage from './StylesPage.svelte'

  interface Props {
    panel: Panel
    scenery: Scenery
    /** 開啟時停在哪一頁；沒有時是「一般」。 */
    page?: string
    /** 開啟前主畫面上推桿的高度；沒有顯示推桿時沒有。 */
    measured?: Measured
    preview: FlyoutPreview
    onback: () => void
    /** 重看使用教學。 */
    ontour: () => void
  }

  let { panel, scenery, page: opened, measured, preview, onback, ontour }: Props = $props()

  type PageProps = { panel: Panel; scenery: Scenery; measured?: Measured; preview: FlyoutPreview; ontour: () => void }
  const PAGES = {
    general: { icon: 'cog', page: General },
    appearance: { icon: 'palette', page: Appearance },
    layoutsPage: { icon: 'view-dashboard-outline', page: LayoutsPage },
    stylesPage: { icon: 'tune-vertical', page: StylesPage },
    flyout: { icon: 'tray-arrow-down', page: FlyoutPage, note: 'flyoutNote' },
    shortcuts: { icon: 'keyboard-outline', page: Shortcuts },
    aiPage: { icon: 'creation', page: AiAccess },
    about: { icon: 'information-outline', page: About },
  } as const satisfies Partial<Record<MessageKey, { icon: SettingIcon; page: Component<any>; note?: MessageKey }>>
  type Fixed = keyof typeof PAGES
  const ABOVE: Fixed[] = ['general', 'appearance', 'layoutsPage', 'stylesPage', 'flyout', 'shortcuts']
  const BELOW: Fixed[] = ['aiPage', 'about']
  const ADD = 'addPlugin'
  /** 插件的頁面名稱；識別碼由插件決定，加上前綴才不會和固定的頁面相同。 */
  const pageOf = (plugin: string) => `plugin:${plugin}`

  /** 內建的排法與樣式不能停用，選項在固定的頁面，不必另外列。 */
  const isListed = ({ builtin, provides }: Plugin) => !builtin || provides.some((ability) => ability !== 'layouts' && ability !== 'styles')
  const plugins = $derived(panel.plugins.filter(isListed))
  /** 沒有自行加入的插件時，第二段不顯示。 */
  const sections = $derived(
    [
      { heading: t('builtin'), plugins: plugins.filter(({ builtin }) => builtin) },
      { heading: t('addedByYou'), plugins: plugins.filter(({ builtin }) => !builtin) },
    ].filter((section) => section.plugins.length > 0),
  )
  const names = $derived([...ABOVE, ...plugins.map(({ id }) => pageOf(id)), ADD, ...BELOW])

  // 只決定一開始在哪一頁
  // svelte-ignore state_referenced_locally
  let chosen = $state<string>(opened ?? 'general')
  // 正在看的插件被移除時，停在「加入插件」
  const page = $derived(names.includes(chosen) ? chosen : ADD)
  const plugin = $derived(plugins.find(({ id }) => pageOf(id) === page))
  const note = $derived(page in PAGES && 'note' in PAGES[page as Fixed] ? t((PAGES[page as Fixed] as { note: MessageKey }).note) : undefined)
  const Current = $derived(page in PAGES ? (PAGES[page as Fixed].page as Component<PageProps>) : null)
  const title = $derived(plugin ? panel.say(plugin.name) : page === ADD ? t('addPluginPage') : t(page as Fixed))
  const about = $derived(
    plugin &&
      [
        // 內建插件的版本和 SoundFader 相同，不必列出
        ...(plugin.builtin ? [t('builtin')] : [t('external'), plugin.version]),
        abilitiesOf(plugin),
        plugin.software && panel.say(plugin.software),
      ]
        .filter(Boolean)
        .join(' · '),
  )

  /** 沒有要連線的軟體時沒有連線狀態，不顯示燈號。 */
  const lampOf = (plugin: Plugin) =>
    hasDevice(plugin) ? (panel.lamps.find((lamp) => lamp.id === plugin.id)?.state ?? 'offline') : undefined

  /** 窄視窗打開頁面清單。 */
  let listing = $state(false)
  let nav: HTMLElement
  let opener: HTMLElement

  async function toggleList() {
    listing = !listing
    if (!listing) return
    await tick()
    nav.querySelector<HTMLElement>('[aria-selected=true]')?.focus()
  }

  function choose(name: string) {
    chosen = name
    listing = false
  }

  const show = (tab: HTMLElement) => tab.scrollIntoView({ block: 'nearest' })

  /** 清單的長度會隨插件與視窗改變。 */
  function fades(list: HTMLElement) {
    const observer = new ResizeObserver(() => fadeEdges(list))
    observer.observe(list)
    for (const child of list.children) observer.observe(child)
    return () => observer.disconnect()
  }

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLElement }) {
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key]
    if (!step) return
    event.preventDefault()
    chosen = names[(names.indexOf(page) + step + names.length) % names.length]
    event.currentTarget.querySelector<HTMLElement>(`[data-page=${CSS.escape(chosen)}]`)?.focus()
  }

  /** Esc 先關清單，再按一次才離開設定。 */
  function closeList(event: KeyboardEvent) {
    if (event.key !== 'Escape' || !listing) return
    event.preventDefault()
    listing = false
    opener.focus()
  }
</script>

<svelte:window
  onkeydowncapture={closeList}
  onpointerdown={({ target }) => {
    if (listing && !(target as Element).closest('[data-pages]')) listing = false
  }}
/>

{#snippet tab(name: string, icon: SettingIcon, label: string, lamp?: LampView['state'])}
  <button
    type="button"
    role="tab"
    data-page={name}
    aria-selected={name === page}
    tabindex={name === page ? 0 : -1}
    onclick={() => choose(name)}
    {@attach name === page && show}
  >
    <span class="icon"><Icon name={icon} />{#if lamp}<span class="lamp"><LampDot state={lamp} /></span>{/if}</span>
    <span class="name">{label}</span>
  </button>
{/snippet}

<div class="settings">
  <div class="bar">
    <button type="button" onclick={onback}><span class="icon"><Icon name="arrow-left" /></span>{t('back')}</button>
    <button type="button" data-pages aria-expanded={listing} bind:this={opener} onclick={toggleList}>
      <span class="icon"><Icon name="menu" /></span>{t('pages')}
    </button>
  </div>
  <nav class={{ listing }} data-pages data-scroll data-fades bind:this={nav} onscroll={(event) => fadeEdges(event.currentTarget)} {@attach fades}>
    <button type="button" class="back" onclick={onback}><span class="icon"><Icon name="arrow-left" /></span><span>{t('back')}</span></button>
    <div class="tabs" role="tablist" aria-orientation="vertical" tabindex="-1" {onkeydown}>
      {#each ABOVE as name (name)}{@render tab(name, PAGES[name].icon, t(name))}{/each}
      {#each sections as { heading, plugins } (heading)}
        <span class="heading" role="presentation">{t('plugins')} · {heading}</span>
        {#each plugins as plugin (plugin.id)}
          {@render tab(pageOf(plugin.id), hasDevice(plugin) ? 'speaker' : 'puzzle-outline', panel.say(plugin.name), lampOf(plugin))}
        {/each}
      {/each}
      {@render tab(ADD, 'plus', t('addPluginPage'))}
      <span class="space" role="presentation"></span>
      {#each BELOW as name (name)}{@render tab(name, PAGES[name].icon, t(name))}{/each}
    </div>
  </nav>
  {#key page}
    <div class="pane scroll" role="tabpanel" aria-label={title}>
      <div class="content">
        <h2>{title}</h2>
        {#if about ?? note}<p>{about ?? note}</p>{/if}
        {#if plugin}
          <PluginPage {panel} {plugin} />
        {:else if Current}
          <Current {panel} {scenery} {measured} {preview} {ontour} />
        {:else}
          <AddPlugin {panel} onadded={(id) => (chosen = pageOf(id))} />
        {/if}
      </div>
    </div>
  {/key}
</div>

<style>
  .settings {
    position: relative;
    display: grid;
    flex: 1;
    grid-template-columns: 208px minmax(0, 1fr);
    min-height: 0;
    line-height: 20px;
  }

  .icon {
    position: relative;
    display: block;
    flex: none;
    width: var(--set-icon);
    height: var(--set-icon);
  }

  .lamp {
    position: absolute;
    right: -3px;
    bottom: -3px;
    border-radius: 50%;
    background: #1a202d;
    box-shadow: 0 0 0 2px #1a202d;
  }

  nav {
    --scrollbar: 0.4;

    display: flex;
    flex-direction: column;
    gap: 2px;
    background: var(--set-side);
    min-height: 0;
    padding: 12px 8px;
    border-right: 1px solid var(--set-line);
    overflow: hidden auto;

    &:global([data-more-above]) {
      --fade-top: 36px;
    }

    &:global([data-more-below]) {
      --fade-bottom: 36px;
    }

    &::-webkit-scrollbar {
      width: 8px;
    }

    button {
      position: relative;
      display: grid;
      flex: none;
      grid-template-columns: var(--set-icon) minmax(0, 1fr);
      align-items: center;
      gap: 12px;
      min-height: 36px;
      padding: 4px 12px;
      border: 0;
      background: none;
      color: var(--dim);
      text-align: left;

      &:hover {
        background: var(--set-card);
        color: var(--text);
      }

      &:focus-visible {
        outline-offset: -2px;
      }

      &[aria-selected='true'] {
        background: var(--set-line);
        color: var(--text);

        &::before {
          content: '';
          position: absolute;
          top: 10px;
          left: 0;
          width: 3px;
          height: 16px;
          border-radius: 2px;
          background: var(--live);
        }
      }
    }
  }

  .tabs {
    display: flex;
    flex: 1 0 auto;
    flex-direction: column;
    gap: 2px;
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .heading {
    padding: 12px 12px 4px;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }

  /* 「AI 工具」與「關於」固定在最下面 */
  .space {
    flex: 1 0 12px;
  }

  .bar {
    display: none;
    background: var(--set-side);
  }

  .pane {
    container: pane / inline-size;
    min-width: 0;
    padding: 24px 24px 32px;
    background: var(--set-page);
    overflow: hidden auto;
    scrollbar-gutter: stable both-edges;
  }

  .content {
    max-width: 800px;
    margin-inline: auto;
  }

  h2 {
    margin: 0 0 20px;
    font-size: 28px;
    font-weight: 600;
    line-height: 36px;

    &:has(+ p) {
      margin-bottom: 4px;
    }
  }

  p {
    margin: 0 0 20px;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }

  @container panel (max-width: 735px) {
    .settings {
      grid-template-rows: auto minmax(0, 1fr);
      grid-template-columns: minmax(0, 1fr);
    }

    .bar {
      display: flex;
      justify-content: space-between;
      padding: 6px 16px;
      border-bottom: 1px solid var(--set-line);

      button {
        display: flex;
        align-items: center;
        gap: 10px;
        min-height: 32px;
        margin-inline: -8px;
        padding: 4px 8px;
        border: 0;
        background: none;
      }
    }

    nav {
      display: none;

      &.listing {
        position: absolute;
        top: 48px;
        right: 8px;
        z-index: 8;
        display: flex;
        width: 240px;
        max-width: calc(100% - 16px);
        max-height: calc(100% - 56px);
        border: 1px solid var(--popup-line);
        border-radius: 8px;
        background: var(--popup);
        box-shadow: var(--popup-shadow);
      }

      .back {
        display: none;
      }
    }

    .pane {
      padding: 20px 16px 28px;
      scrollbar-gutter: auto;
    }
  }
</style>

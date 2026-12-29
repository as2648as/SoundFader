<script lang="ts">
  import type { Component } from 'svelte'
  import LampDot from '../components/LampDot.svelte'
  import { t, type MessageKey } from '../i18n/index.svelte.ts'
  import { hasDevice, type Plugin } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'
  import type { LampView } from '../state/view.ts'
  import { abilitiesOf } from './abilities.ts'
  import About from './About.svelte'
  import AddPlugin from './AddPlugin.svelte'
  import AiAccess from './AiAccess.svelte'
  import Appearance from './Appearance.svelte'
  import General from './General.svelte'
  import Operation from './Operation.svelte'
  import PluginPage from './PluginPage.svelte'
  import Scenes from './Scenes.svelte'

  interface Props {
    panel: Panel
    scenery: Scenery
    onback: () => void
    /** 重看使用教學。 */
    ontour: () => void
  }

  let { panel, scenery, onback, ontour }: Props = $props()

  type PageComponent = Component<{ panel: Panel; scenery: Scenery; ontour: () => void }>
  const PAGES = {
    general: General as PageComponent,
    appearance: Appearance as PageComponent,
    operation: Operation as PageComponent,
    scenes: Scenes as PageComponent,
    aiPage: AiAccess as PageComponent,
    about: About as PageComponent,
  } satisfies Partial<Record<MessageKey, PageComponent>>
  type Fixed = keyof typeof PAGES
  const ABOVE: Fixed[] = ['general', 'appearance', 'operation', 'scenes']
  const BELOW: Fixed[] = ['aiPage', 'about']
  const ADD = 'addPlugin'
  /** 插件的頁面名稱；識別碼由插件決定，加上前綴才不會和固定的頁面相同。 */
  const pageOf = (plugin: string) => `plugin:${plugin}`

  const { plugins } = $derived(panel)
  /** 沒有自行加入的插件時，第二段不顯示。 */
  const sections = $derived(
    [
      { heading: t('builtin'), plugins: plugins.filter(({ builtin }) => builtin) },
      { heading: t('addedByYou'), plugins: plugins.filter(({ builtin }) => !builtin) },
    ].filter((section) => section.plugins.length > 0),
  )
  const names = $derived([...ABOVE, ...plugins.map(({ id }) => pageOf(id)), ADD, ...BELOW])

  let chosen = $state<string>('general')
  // 正在看的插件被移除時，停在「加入插件」
  const page = $derived(names.includes(chosen) ? chosen : ADD)
  const plugin = $derived(plugins.find(({ id }) => pageOf(id) === page))
  const Current = $derived(page in PAGES ? PAGES[page as Fixed] : null)
  const title = $derived(plugin ? panel.say(plugin.name) : (page === ADD ? t('addPluginPage') : t(page as Fixed)))

  /** 只有排法的插件沒有連線狀態，不顯示燈號。 */
  const lampOf = (plugin: Plugin) =>
    hasDevice(plugin) ? (panel.lamps.find((lamp) => lamp.id === plugin.id)?.state ?? 'offline') : null

  /** 窄視窗的分頁排成一列，放不下時把選到的捲到中間。 */
  const center = (tab: HTMLElement) => tab.scrollIntoView({ block: 'nearest', inline: 'center' })

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLElement }) {
    const step = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 }[event.key]
    if (!step) return
    event.preventDefault()
    chosen = names[(names.indexOf(page) + step + names.length) % names.length]
    event.currentTarget.querySelector<HTMLElement>(`[data-page=${CSS.escape(chosen)}]`)?.focus()
  }
</script>

{#snippet tab(name: string, label: string, plugin?: { lamp: LampView['state'] | null; note: string })}
  <button
    type="button"
    role="tab"
    aria-label={plugin && label}
    aria-describedby={plugin?.note ? `${name}-abilities` : undefined}
    data-page={name}
    aria-selected={name === page}
    tabindex={name === page ? 0 : -1}
    onclick={() => (chosen = name)}
    {@attach name === page && center}
  >
    {#if plugin}
      <!-- 沒有燈號時留下位置，名稱才會對齊 -->
      <span class="lamp">{#if plugin.lamp}<LampDot state={plugin.lamp} />{/if}</span>
      <span>{label}{#if plugin.note}<small id="{name}-abilities">{plugin.note}</small>{/if}</span>
    {:else}{label}{/if}
  </button>
{/snippet}

<div class="settings">
  <nav>
    <button type="button" class="back" onclick={onback}>← {t('back')}</button>
    <div class="tabs" role="tablist" aria-orientation="vertical" tabindex="-1" {onkeydown}>
      {#each ABOVE as name (name)}{@render tab(name, t(name))}{/each}
      {#each sections as { heading, plugins } (heading)}
        <span class="heading" role="presentation">{t('plugins')} · {heading}</span>
        {#each plugins as plugin (plugin.id)}
          {@render tab(pageOf(plugin.id), panel.say(plugin.name), { lamp: lampOf(plugin), note: abilitiesOf(plugin) })}
        {/each}
      {/each}
      {@render tab(ADD, `＋ ${t('addPluginPage')}`)}
      <span class="line" role="presentation"></span>
      {#each BELOW as name (name)}{@render tab(name, t(name))}{/each}
    </div>
  </nav>
  {#key page}
    <div class="pane scroll" role="tabpanel" aria-label={title}>
      <div class={['content', { wide: page === 'appearance' }]}>
        <h2>{title}</h2>
        {#if plugin}
          <PluginPage {panel} {plugin} />
        {:else if Current}
          <Current {panel} {scenery} {ontour} />
        {:else}
          <AddPlugin {panel} onadded={(id) => (chosen = pageOf(id))} />
        {/if}
      </div>
    </div>
  {/key}
</div>

<style>
  .settings {
    display: grid;
    flex: 1;
    grid-template-columns: 168px minmax(0, 1fr);
    min-height: 0;
  }

  nav,
  .tabs {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  nav {
    padding: 14px 10px;
    border-right: 1px solid var(--line);
    overflow: auto;
    scrollbar-width: none;

    button {
      min-height: 36px;
      padding: 6px 12px;
      border: 0;
      background: none;
      color: var(--dim);
      text-align: left;
      white-space: nowrap;

      &[role='tab'] {
        display: flex;
        align-items: center;
        gap: 9px;
      }

      small {
        display: block;
        color: var(--dim);
        font-size: 11px;
        line-height: 1.3;
      }

      &:hover {
        color: var(--text);
      }

      &[aria-selected='true'] {
        background: var(--raise);
        box-shadow: inset 3px 0 var(--live);
        color: var(--text);
      }
    }

    .back {
      margin-bottom: 10px;
      color: var(--text);
    }
  }

  .lamp {
    flex: none;
    width: 9px;
  }

  .heading {
    padding: 14px 12px 4px;
    color: var(--dim);
    font-size: 12px;
  }

  .line {
    margin: 8px 4px;
    border-top: 1px solid var(--line);
  }

  .pane {
    container: pane / inline-size;
    min-width: 0;
    padding: 20px 28px 28px;
    background: var(--panel);
    overflow: hidden auto;
  }

  .content {
    max-width: 560px;

    &.wide {
      max-width: 720px;
    }

    :global(h3) {
      margin: 24px 0 8px;
      color: var(--dim);
      font-size: 13px;
      font-weight: 600;
    }

    :global(.note) {
      display: block;
      margin-top: 8px;
      color: var(--dim);
      font-size: 12px;
    }

    :global(h2 + *) {
      margin-top: 0;
    }

    :global(.segmented) {
      display: flex;
      width: max-content;
      max-width: 100%;
    }

    :global(.segmented button) {
      min-width: 0;
      padding: 3px 8px;
      white-space: normal;
    }
  }

  h2 {
    margin: 0 0 12px;
    font-size: 18px;
  }

  @container panel (max-width: 640px) {
    .settings {
      grid-template-rows: auto minmax(0, 1fr);
      grid-template-columns: minmax(0, 1fr);
    }

    nav,
    .tabs {
      flex-direction: row;
    }

    nav {
      justify-content: safe center;
      padding: 8px;
      border-right: 0;
      border-bottom: 1px solid var(--line);

      button {
        flex: none;

        &[aria-selected='true'] {
          box-shadow: inset 0 -3px var(--live);
        }

        /* 排成一列時放不下，插件的頁面上仍然看得到 */
        small {
          display: none;
        }
      }

      .lamp:empty {
        display: none;
      }

      .back {
        margin: 0;
      }
    }

    /* 縮小的話，捲到最後會少了右側的留白 */
    .tabs {
      flex: none;
    }

    .heading {
      flex: none;
      align-self: center;
      padding: 0 4px 0 12px;
    }

    .line {
      display: none;
    }

    .pane {
      padding: 16px 16px 28px;
    }

    .content {
      max-width: none;
    }
  }
</style>

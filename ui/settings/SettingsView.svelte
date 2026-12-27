<script lang="ts">
  import type { Component } from 'svelte'
  import { t, type MessageKey } from '../i18n/index.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'
  import About from './About.svelte'
  import Appearance from './Appearance.svelte'
  import Connections from './Connections.svelte'
  import General from './General.svelte'
  import Operation from './Operation.svelte'
  import Scenes from './Scenes.svelte'

  interface Props {
    panel: Panel
    scenery: Scenery
    onback: () => void
  }

  let { panel, scenery, onback }: Props = $props()

  type PageComponent = Component<{ panel: Panel; scenery: Scenery }>
  const PAGES = {
    general: General as PageComponent,
    appearance: Appearance,
    operation: Operation as PageComponent,
    scenes: Scenes as PageComponent,
    connections: Connections as PageComponent,
    about: About as PageComponent,
  } satisfies Partial<Record<MessageKey, PageComponent>>
  type Page = keyof typeof PAGES
  const NAMES = Object.keys(PAGES) as Page[]

  let page = $state<Page>('general')
  const Current = $derived(PAGES[page])

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLElement }) {
    const step = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 }[event.key]
    if (!step) return
    event.preventDefault()
    page = NAMES[(NAMES.indexOf(page) + step + NAMES.length) % NAMES.length]
    event.currentTarget.querySelector<HTMLElement>(`[data-page=${page}]`)?.focus()
  }
</script>

<div class="settings">
  <nav>
    <button type="button" class="back" onclick={onback}>← {t('back')}</button>
    <div class="tabs" role="tablist" aria-orientation="vertical" tabindex="-1" {onkeydown}>
      {#each NAMES as name (name)}
        <button
          type="button"
          role="tab"
          data-page={name}
          aria-selected={name === page}
          tabindex={name === page ? 0 : -1}
          onclick={() => (page = name)}>{t(name)}</button
        >
      {/each}
    </div>
  </nav>
  {#key page}
    <div class="pane scroll" role="tabpanel" aria-label={t(page)}>
      <div class={['content', { wide: page === 'appearance' }]}>
        <h2>{t(page)}</h2>
        <Current {panel} {scenery} />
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
      }

      .back {
        margin: 0;
      }
    }

    .pane {
      padding: 16px 16px 28px;
    }

    .content {
      max-width: none;
    }
  }
</style>

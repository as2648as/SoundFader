<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { Direction, Settings, ViewMode } from '../state/api.ts'
  import type { LampView } from '../state/view.ts'
  import Segmented from './base/Segmented.svelte'
  import StatusLamp from './StatusLamp.svelte'

  interface Props {
    lamps: LampView[]
    /** 設定頁開著時，只留下和畫面切換無關的按鈕。 */
    inSettings: boolean
    /** 第一次開啟時還沒有可以切換的畫面。 */
    lampsOnly?: boolean
    mode: ViewMode
    direction: Direction
    unread: number
    /** 未讀訊息裡有警告，鈴鐺改用黃色。 */
    unreadWarning: boolean
    messagesOpen: boolean
    layoutOpen: boolean
    outputPosition: Settings['outputPosition']
    positionOpen: boolean
    onmode: (mode: ViewMode) => void
    ondirection: (direction: Direction) => void
    onlayout: () => void
    onposition: () => void
    onedit: () => void
    onsettings: () => void
    onmessages: () => void
    /** 編輯版面時的工具，取代「編輯版面」按鈕。 */
    editTools?: Snippet
  }

  let {
    lamps,
    inSettings,
    lampsOnly = false,
    mode,
    direction,
    unread,
    unreadWarning,
    messagesOpen,
    layoutOpen,
    outputPosition,
    positionOpen,
    onmode,
    ondirection,
    onlayout,
    onposition,
    onedit,
    onsettings,
    onmessages,
    editTools,
  }: Props = $props()

  const PATHS = {
    single: 'M2.5 3.5h11v9h-11z',
    overview: 'M2.5 2.5h4.5v4.5h-4.5zM9 2.5h4.5v4.5H9zM2.5 9h4.5v4.5h-4.5zM9 9h4.5v4.5H9z',
    vertical: 'M4 2v12M8 2v12M12 2v12M2.5 10h3M6.5 5h3M10.5 8h3',
    horizontal: 'M2 4h12M2 8h12M2 12h12M10 2.5v3M5 6.5v3M8 10.5v3',
  }
  /** 視窗外框加上輸出所在的那一側；自動時畫左側。 */
  const LEFT = 'M2 3h12v10H2zM6 3v10M3.5 5.5h1M3.5 8h1'
  const POSITIONS = {
    auto: LEFT,
    left: LEFT,
    top: 'M2 3h12v10H2zM2 6h12',
    right: 'M2 3h12v10H2zM10 3v10M11.5 5.5h1M11.5 8h1',
  }
</script>

{#snippet picture(name: ViewMode | Direction)}
  <svg class="picture" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={PATHS[name]} /></svg>
{/snippet}

<footer class={{ editing: editTools }}>
  {#each lamps as lamp (lamp.id)}
    <StatusLamp {lamp} />
    {#if lamp.summary && !lampsOnly}<span class="summary">{lamp.summary}</span>{/if}
  {/each}
  <div class={['tools', { settings: inSettings }]} hidden={lampsOnly}>
    {#if mode === 'overview'}
      <button
        type="button"
        class="tool layout"
        data-opens="layout"
        aria-expanded={layoutOpen}
        title={t('overviewLayout')}
        aria-label={t('overviewLayout')}
        onclick={onlayout}
      >
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <path d="M2 2.5h5.5v11H2zM9.5 2.5H14v4.5H9.5zM9.5 9H14v4.5H9.5z" />
        </svg>
      </button>
    {:else}
      <button
        type="button"
        class="tool position"
        data-opens="position"
        aria-expanded={positionOpen}
        title={t('outputPosition')}
        aria-label={t('outputPosition')}
        onclick={onposition}
      >
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={POSITIONS[outputPosition]} /></svg>
      </button>
    {/if}
    <Segmented
      label="{t('single')} / {t('overview')}"
      options={[
        { value: 'single', label: t('single') },
        { value: 'overview', label: t('overview') },
      ]}
      value={mode}
      onchange={onmode}
      icon={picture}
    />
    <Segmented
      label="{t('vertical')} / {t('horizontal')}"
      options={[
        { value: 'vertical', label: t('vertical') },
        { value: 'horizontal', label: t('horizontal') },
      ]}
      value={direction}
      onchange={ondirection}
      icon={picture}
    />
    {#if editTools}
      {@render editTools()}
    {:else}
      <button type="button" class="tool" data-tour="edit" title={t('editLayout')} aria-label={t('editLayout')} onclick={onedit}>
        <svg class="round" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <path
            d="M3 13l.7-3L10.8 2.9a1.2 1.2 0 0 1 1.7 0l.6.6a1.2 1.2 0 0 1 0 1.7L6 12.3 3 13ZM9.6 4.1l2.3 2.3"
          />
        </svg>
      </button>
    {/if}
    <button
      type="button"
      class="tool"
      data-tour="settings"
      aria-pressed={inSettings}
      title={t('settings')}
      aria-label={t('settings')}
      onclick={onsettings}
    >
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
        <circle cx="8" cy="8" r="4.6" />
        <circle cx="8" cy="8" r="1.7" stroke-width="1.2" />
        <circle cx="8" cy="8" r="6.1" stroke-width="1.9" stroke-dasharray="2.4 2.39" />
      </svg>
    </button>
    <button
      type="button"
      data-opens="messages"
      class={['tool bell', { unread, warning: unreadWarning }]}
      aria-pressed={messagesOpen}
      title={t('messages')}
      aria-label={unread ? `${t('messages')} (${unread})` : t('messages')}
      onclick={onmessages}
    >
      {#key unread}
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <path d="M3.5 11.5h9M4.5 11.5V7a3.5 3.5 0 0 1 7 0v4.5M6.8 13.6h2.4" />
        </svg>
      {/key}
      {#if unread}<span class="count">{unread}</span>{/if}
    </button>
  </div>
</footer>

<style>
  footer {
    display: flex;
    flex: none;
    align-items: center;
    gap: 14px;
    height: 43px;
    padding: 0 12px;
    border-top: 1px solid var(--line);
    color: var(--dim);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    scrollbar-width: none;
  }

  .summary {
    margin-left: -6px;
    opacity: 0.8;
  }

  .tools {
    --segment-height: 28px;

    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
    margin-left: auto;

    &[hidden] {
      display: none;
    }
  }

  /* 最後三個是編輯、設定與訊息 */
  .settings > :global(:not(:nth-last-child(-n + 3))) {
    display: none;
  }

  /* 編輯版面的工具也用同樣的圖示按鈕 */
  .tools :global {
    .tool {
      display: grid;
      place-items: center;
      width: 32px;
      min-height: 28px;
      padding: 0;
      border-color: transparent;
      background: none;
      color: var(--dim);
      font-size: 12px;
      line-height: 1;
      opacity: 0.75;

      &:is(:hover, :focus-visible, [aria-pressed='true']) {
        background: var(--raise);
        color: var(--text);
        opacity: 1;
      }

      &:disabled {
        background: none;
        color: var(--dim);
        opacity: 0.35;
      }
    }
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }

  .picture {
    fill: currentColor;
  }

  .round {
    stroke-linejoin: round;
  }

  .bell {
    --alert: var(--live);
    --on-alert: var(--on-live);

    position: relative;

    &.warning {
      --alert: var(--warn);
      --on-alert: #241a02;
    }

    &.unread {
      background: color-mix(in srgb, var(--alert) 17%, transparent);
      color: var(--alert);
      opacity: 1;

      svg {
        transform-origin: 50% 15%;
        animation: ring 0.5s ease-in-out 4 both;
      }
    }
  }

  .count {
    position: absolute;
    top: 1px;
    right: 1px;
    min-width: 14px;
    height: 14px;
    padding: 0 3px;
    border-radius: 7px;
    background: var(--alert);
    color: var(--on-alert);
    font: 700 10px/14px sans-serif;
    text-align: center;
  }

  @keyframes ring {
    0%,
    100% {
      rotate: 0deg;
    }

    25% {
      rotate: 16deg;
    }

    75% {
      rotate: -16deg;
    }
  }

  @container panel (max-width: 640px) {
    footer {
      gap: 10px;
      overflow-x: auto;
    }
  }

  @container panel (max-width: 700px) {
    .summary {
      display: none;
    }
  }

  @container panel (max-width: 800px) {
    .editing .position {
      display: none;
    }
  }

  /* 編輯版面時按鈕較多，先隱藏燈號的名稱，再隱藏較少用的按鈕 */
  @container panel (max-width: 760px) {
    .editing :global(.lamp .name),
    .editing .summary {
      display: none;
    }
  }

  @container panel (max-width: 600px) {
    .editing .tools {
      --segment-width: 26px;

      gap: 4px;
    }
  }

  @container panel (max-width: 520px) {
    .editing :is(.layout, .bell) {
      display: none;
    }
  }

  @container panel (max-width: 440px) {
    footer {
      padding: 0 8px;
    }

    .tools {
      --segment-width: 26px;

      gap: 4px;
    }

    .tools :global(.tool) {
      width: 27px;
    }
  }
</style>

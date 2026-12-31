<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { LampView } from '../state/view.ts'
  import { fitTools } from './fit-tools.ts'
  import StatusLamp from './StatusLamp.svelte'

  interface Props {
    lamps: LampView[]
    /** 設定頁開著時，只留下和畫面切換無關的按鈕。 */
    inSettings: boolean
    /** 第一次開啟時還沒有可以切換的畫面。 */
    lampsOnly?: boolean
    unread: number
    /** 未讀訊息裡有警告，鈴鐺改用黃色。 */
    unreadWarning: boolean
    messagesOpen: boolean
    /** 小工具；傳入放不下、收起來的。 */
    widgets: Snippet<[tucked: readonly string[]]>
    /** 收起來的小工具正在清單裡顯示，這時不能重新決定要收起哪些。 */
    listOpen: boolean
    /** 選擇要顯示哪些小工具。 */
    onmenu: (event: MouseEvent) => void
    /** 目前的排法的按鈕與切換排法。 */
    layoutTools: Snippet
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
    unread,
    unreadWarning,
    messagesOpen,
    widgets,
    listOpen,
    onmenu,
    layoutTools,
    onedit,
    onsettings,
    onmessages,
    editTools,
  }: Props = $props()

  let tucked = $state.raw<string[]>([])
</script>

<!-- 右鍵只是捷徑，選單裡的小工具在設定的插件頁也能開關 -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<footer
  {@attach !listOpen && ((bar) => fitTools(bar, (widgets) => (tucked = widgets)))}
  oncontextmenu={lampsOnly ? undefined : onmenu}
>
  <div class="lamps" data-shrinks>
    {#each lamps as lamp (lamp.id)}<StatusLamp {lamp} />{/each}
  </div>
  {#if !lampsOnly}
    {#if lamps.length > 0}<span class="line" aria-hidden="true"></span>{/if}
    {@render widgets(tucked)}
  {/if}
  <div class="tools" hidden={lampsOnly}>
    {#if !inSettings}{@render layoutTools()}{/if}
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
    height: 30px;
    padding: 0 6px;
    border-top: 1px solid var(--line);
    background: var(--bar);
    color: var(--dim);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
  }

  /* 燈號很多時可以捲動，右邊的按鈕才不會被擠出去 */
  .lamps {
    display: flex;
    min-width: 0;
    overflow: auto hidden;
    scrollbar-width: none;
  }

  .tools {
    --segment-width: 28px;
    --segment-height: 24px;

    display: flex;
    flex: none;
    align-items: center;
    gap: 2px;
    margin-left: auto;
  }

  footer :global(.line) {
    flex: none;
    width: 1px;
    height: 14px;
    margin: 0 5px;
    background: var(--line);
  }

  /* 後面沒有小工具時不必分隔 */
  .lamps + .line:not(:global(:has(+ [data-widget]))) {
    display: none;
  }

  /* 小工具與編輯版面的工具也用同樣的按鈕 */
  footer :global {
    .tool {
      display: grid;
      place-items: center;
      width: 28px;
      height: 24px;
      min-height: 24px;
      padding: 0;
      border-color: transparent;
      background: none;
      color: var(--dim);
      font-size: 12px;
      line-height: 1;
      opacity: 0.75;

      &:is(:hover, :focus-visible, [aria-pressed='true'], [aria-expanded='true']) {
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
</style>

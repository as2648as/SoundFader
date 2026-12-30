<!-- 一小塊圖示與文字；有動作或內容時是按鈕 -->
<script lang="ts">
  import { untrack } from 'svelte'
  import type { ChipPart } from '../../../layout-plugins/view.ts'
  import type { PartUi } from '../parts.svelte.ts'

  let { ui, part }: { ui: Pick<PartUi, 'panel' | 'popups' | 'onerror'>; part: ChipPart } = $props()

  const { panel, popups } = $derived(ui)
  const { icon, text = '', tip = '', action, popup } = $derived(part)
  const opens = $derived(popup !== undefined)

  let button = $state<HTMLElement>()

  $effect(() => {
    const owner = opens ? button : undefined
    return owner && (() => popups.closePanel(owner))
  })

  function onclick() {
    if (action && !panel.editor.active) void panel.runFunction(action)
    if (popup) popups.togglePanel(button!, tip || text, draw)
  }

  /** 插件的程式會讀取面板的狀態，不能因此重畫。 */
  const draw = (element: HTMLElement) =>
    untrack(() => {
      const attempt = <Result,>(run: () => Result) => {
        try {
          return run()
        } catch (error) {
          ui.onerror(error)
        }
      }
      const stop = attempt(() => popup!(element))
      return () => {
        if (typeof stop === 'function') attempt(stop)
        element.replaceChildren()
      }
    })
</script>

{#snippet content()}
  {#if icon}<svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d={icon} /></svg>{/if}{#if text}<span>{text}</span>{/if}
{/snippet}

{#if action || popup}
  <button
    type="button"
    class={['chip', part.state]}
    title={tip || text}
    aria-label={[text, tip].filter(Boolean).join('：')}
    aria-haspopup={opens ? 'dialog' : undefined}
    aria-expanded={opens ? popups.panelOwner === button : undefined}
    bind:this={button}
    {onclick}
  >
    {@render content()}
  </button>
{:else}
  <div class={['chip', part.state]} title={tip || text} role={text ? undefined : 'img'} aria-label={text ? undefined : tip}>{@render content()}</div>
{/if}

<style>
  .chip {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    max-width: 100%;
    height: 24px;
    min-height: 24px;
    padding: 0 7px;
    border: 0;
    border-radius: 5px;
    background: none;
    color: var(--dim);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    line-height: 16px;
    white-space: nowrap;
  }

  button {
    &:is(:hover, :focus-visible, [aria-expanded='true']) {
      background: var(--raise);
      color: var(--text);
    }

    &:focus-visible {
      outline-offset: -2px;
    }
  }

  .notice {
    color: var(--live);
  }

  .warning {
    color: var(--warn);
  }

  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }

  span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>

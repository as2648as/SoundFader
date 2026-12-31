<!--
  一個設定是一列：圖示、標題與說明、一個控制項。沒有圖示也留位置，標題才會在同一條線；
  放不下時控制項換到下一行，右緣不變。尺寸在 ui/styles/tokens.css 的 `--set-*`。
  窄視窗的說明移到下面用整列的寬度，圖示與控制項對齊標題；標題先自己換行，剩不到 80px 才讓控制項換行。
-->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from './Icon.svelte'
  import type { SettingIcon } from './icons.ts'

  interface Props {
    icon?: SettingIcon
    title: string
    note?: string
    /** 說明是要處理的問題，用黃色。 */
    bad?: boolean
    /** 內容是操作的結果，改變時由螢幕閱讀器念出來。 */
    live?: 'status' | 'alert'
    /** 不能用時整列變淡並保留在原位。 */
    disabled?: boolean
    /** 控制項；`toggle` 有寫時不使用。 */
    children?: Snippet
    /** 按整列展開或收合；`summary` 是收合時看得到的摘要。 */
    toggle?: { open: boolean; summary?: string; onchange: () => void }
  }

  let { icon, title, note, bad = false, live, disabled = false, children, toggle }: Props = $props()
</script>

{#snippet content(control: Snippet | undefined)}
  <span class="icon">{#if icon}<Icon name={icon} />{/if}</span>
  <span class="line">
    <span class="text" role={live}>
      <span class="title">{title}</span>
      {#if note}<small class={{ bad }}>{note}</small>{/if}
    </span>
    {#if control}<fieldset class="control" role="none" {disabled}>{@render control()}</fieldset>{/if}
  </span>
{/snippet}

{#if toggle}
  {#snippet arrow()}
    <span class="summary">{toggle.summary}</span>
    <svg class="arrow" width="10" height="20" viewBox="6 0 12 24" aria-hidden="true">
      <path d={toggle.open ? 'M7.41,15.41L12,10.83L16.59,15.41L18,14L12,8L6,14L7.41,15.41Z' : 'M7.41,8.58L12,13.17L16.59,8.58L18,10L12,16L6,10L7.41,8.58Z'} />
    </svg>
  {/snippet}
  <button type="button" class="row" aria-expanded={toggle.open} {disabled} onclick={toggle.onchange}>{@render content(arrow)}</button>
{:else}
  <div class={['row', { disabled }]}>{@render content(children)}</div>
{/if}

<style>
  .row {
    display: grid;
    grid-template-columns: var(--set-icon) minmax(0, 1fr);
    gap: var(--set-gap);
    align-items: center;
    width: 100%;
    min-height: var(--set-row);
    padding: 10px var(--set-pad);
  }

  button {
    border: 0;
    border-radius: 0;
    background: none;
    text-align: left;

    &:hover:enabled {
      background: var(--set-card);
    }

    &:focus-visible {
      border-radius: 8px;
      outline-offset: -2px;
    }
  }

  .disabled {
    opacity: 0.45;

    /* 整列已經變淡 */
    :global(:disabled) {
      opacity: 1;
    }
  }

  .icon {
    display: block;
    width: var(--set-icon);
    height: var(--set-icon);
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px var(--set-gap);
    min-width: 0;
  }

  .text {
    flex: 1 1 200px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .title {
    display: block;
  }

  small {
    display: block;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
    white-space: pre-line;

    &.bad {
      color: var(--warn);
    }
  }

  .control {
    display: flex;
    flex: 0 1 auto;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
    min-width: 0;
    max-width: 100%;
    margin: 0 0 0 auto;
    padding: 0;
    border: 0;
    color: var(--dim);

    > :global(button) {
      min-height: 32px;
      padding: 4px 14px;
    }

    > :global(button:not(.primary)) {
      color: var(--text);
    }
  }

  @container panel (max-width: 735px) {
    .row {
      display: flex;
      flex-wrap: wrap;
      gap: 4px var(--set-gap);
      align-content: center;
    }

    .line,
    .text {
      display: contents;
    }

    .icon {
      flex: none;
    }

    .title {
      flex: 1 1 80px;
      min-width: 0;
      overflow-wrap: anywhere;
    }

    small {
      flex: 1 0 100%;
      order: 1;
      padding-left: calc(var(--set-icon) + var(--set-gap));
      overflow-wrap: anywhere;
    }
  }

  .summary {
    min-width: 0;
    overflow-wrap: anywhere;
    text-align: right;
  }

  .arrow {
    flex: none;
    margin-left: -2px;
  }
</style>

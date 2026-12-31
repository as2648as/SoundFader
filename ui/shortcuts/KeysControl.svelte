<!-- 目前的按鍵，點了直接按新的組合；左邊恢復預設，右邊清除。設定頁和按鈕的側欄共用。 -->
<script lang="ts">
  import { onDestroy } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { Assigning } from './assigning.svelte.ts'
  import type { ShortcutItem } from './items.ts'
  import { keysLabel } from './keyboard.svelte.ts'

  interface Props {
    assigning: Assigning
    item: ShortcutItem
    label: string
    /** 顯示按鍵的按鈕；其他按鈕按下後可能消失，焦點要移到這裡。 */
    button?: HTMLButtonElement
  }

  let { assigning, item, label, button = $bindable() }: Props = $props()

  // 換掉的時候一定先移除，所以只看一開始的
  // svelte-ignore state_referenced_locally
  onDestroy(assigning.stop)

  function assign(keys: string | null) {
    void assigning.assign(keys)
    button?.focus()
  }
</script>

<span class="line">
  {#if item.fixed}
    <kbd>{assigning.text}</kbd>
  {:else}
    {#if item.default !== null && item.keys !== item.default}
      {const restore = $derived(t('shortcutRestore', { keys: keysLabel(item.default) }))}
      <button type="button" class="small" title={restore} aria-label="{label} {restore}" onclick={() => assign(item.default)}>↺</button>
    {/if}
    {#if item.keys !== null}
      <button type="button" class="small" title={t('shortcutClear')} aria-label="{label} {t('shortcutClear')}" onclick={() => assign(null)}>✕</button>
    {/if}
    <button
      type="button"
      class={['keys', { recording: assigning.isRecording, none: item.keys === null }]}
      aria-label="{label} {assigning.text}"
      bind:this={button}
      onclick={assigning.start}
      onblur={assigning.stop}
      onkeydown={assigning.onkeydown}
      onkeyup={assigning.onkeyup}
    >
      {assigning.text}
    </button>
  {/if}
</span>

<style>
  .line {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    min-width: 0;
  }

  .keys {
    min-width: 112px;
    min-height: 32px;
    max-width: 190px;
    color: var(--text);
    overflow-wrap: anywhere;

    &.none {
      color: var(--dim);
    }

    &.recording {
      border-color: var(--live);
      box-shadow: inset 0 0 0 1px var(--live);
      color: var(--text);
    }
  }

  kbd {
    font: inherit;
  }

  .small {
    flex: none;
    width: 30px;
    min-height: 32px;
    padding: 0;
    border-color: transparent;
    background: none;
    color: var(--dim);

    &:hover {
      color: var(--text);
    }
  }

  /* 按鈕的側欄比較窄，很長的組合改成多行 */
  @container shortcut (max-width: 300px) {
    .keys {
      min-width: 88px;
      max-width: 118px;
    }
  }
</style>

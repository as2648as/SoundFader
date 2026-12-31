<!-- 按鈕側欄裡的快捷鍵。設定頁用同樣的內容，見 ui/settings/ShortcutCard.svelte。 -->
<script lang="ts">
  import { tick } from 'svelte'
  import Field from '../components/base/Field.svelte'
  import SwitchRow from '../components/base/SwitchRow.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { Assigning } from './assigning.svelte.ts'
  import type { ShortcutItem, ShortcutSource } from './items.ts'
  import KeysControl from './KeysControl.svelte'

  let { host, item }: { host: ShortcutSource; item: ShortcutItem } = $props()

  const label = $derived(t('shortcut'))
  // svelte-ignore state_referenced_locally
  const assigning = new Assigning(host, () => item)
  let button = $state<HTMLButtonElement>()

  /** 按下的按鈕接著會消失，焦點留在同一列。 */
  function settle(change: () => void) {
    change()
    button?.focus()
  }

  /** 只用鍵盤時，可以直接選擇要不要換。 */
  const focusChoice = (choice: HTMLElement) => void tick().then(() => choice.focus())
</script>

<div class="shortcut">
  <Field {label} group><KeysControl {assigning} {item} {label} bind:button /></Field>
  <div role="status">
    {#if assigning.note}<small class={{ bad: assigning.note.bad }}>{assigning.note.text}</small>{/if}
  </div>
  {#if assigning.canReplace}
    <div class="choices">
      <button type="button" {@attach focusChoice} onclick={() => settle(() => void assigning.replace())}>{t('shortcutReplace')}</button>
      <button type="button" onclick={() => settle(assigning.dismiss)}>{t('cancel')}</button>
    </div>
  {/if}
  {#if item.keys !== null}
    <SwitchRow
      label={t('shortcutGlobal')}
      note={assigning.globalNote ?? undefined}
      checked={item.global}
      disabled={item.blocked !== null && !item.global}
      waits
      onchange={(on) => void assigning.setGlobal(on)}
    />
  {/if}
</div>

<style>
  .shortcut {
    --field-line: transparent;

    container: shortcut / inline-size;
    margin-top: 6px;
    border-top: 1px solid var(--line);
    border-bottom: 1px solid var(--line);
  }

  small {
    display: block;
    padding-bottom: 8px;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;

    &.bad {
      color: #ffd08a;
    }
  }

  .choices {
    display: flex;
    gap: 6px;
    padding-bottom: 10px;
  }
</style>

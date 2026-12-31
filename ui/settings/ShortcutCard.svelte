<!-- 一個快捷鍵：按鍵一列，有設定時多一列「在其他程式中也有效」。按鈕側欄用同樣的內容，見 ui/shortcuts/ShortcutField.svelte。 -->
<script lang="ts">
  import { tick } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { Assigning } from '../shortcuts/assigning.svelte.ts'
  import type { ShortcutItem, ShortcutSource } from '../shortcuts/items.ts'
  import KeysControl from '../shortcuts/KeysControl.svelte'
  import Card from './parts/Card.svelte'
  import type { SettingIcon } from './parts/icons.ts'
  import Row from './parts/Row.svelte'
  import Toggle from './parts/Toggle.svelte'

  interface Props {
    host: ShortcutSource
    item: ShortcutItem
    icon?: SettingIcon
    note?: string
  }

  let { host, item, icon, note }: Props = $props()

  // svelte-ignore state_referenced_locally
  const assigning = new Assigning(host, () => item)
  let button = $state<HTMLButtonElement>()

  /** 按下的按鈕接著會消失，焦點留在同一張卡片。 */
  function settle(change: () => void) {
    change()
    button?.focus()
  }

  /** 只用鍵盤時，可以直接選擇要不要換。 */
  const focusChoice = (choice: HTMLElement) => void tick().then(() => choice.focus())
</script>

<div role="group" aria-label={item.name} data-shortcut={item.id}>
  <Card
    {icon}
    title={item.name}
    note={assigning.note?.text ?? (item.fixed ? t('shortcutFixed') : note)}
    bad={assigning.note?.bad}
    live="status"
  >
    {#snippet control()}<KeysControl {assigning} {item} label={item.name} bind:button />{/snippet}
    {#if assigning.canReplace}
      <Row title={t('shortcutReplaceAsk')}>
        <button type="button" {@attach focusChoice} onclick={() => settle(() => void assigning.replace())}>{t('shortcutReplace')}</button>
        <button type="button" onclick={() => settle(assigning.dismiss)}>{t('cancel')}</button>
      </Row>
    {/if}
    {#if item.keys !== null && !item.fixed}
      <Row
        title={t('shortcutGlobal')}
        note={assigning.globalNote ?? undefined}
        bad={item.global}
        disabled={item.blocked !== null && !item.global}
      >
        <Toggle label="{item.name} {t('shortcutGlobal')}" checked={item.global} waits onchange={(on) => void assigning.setGlobal(on)} />
      </Row>
    {/if}
  </Card>
</div>

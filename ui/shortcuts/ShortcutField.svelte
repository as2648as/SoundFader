<!-- 一個快捷鍵：點按鍵後直接按新的組合。設定頁和按鈕的側欄共用。 -->
<script lang="ts">
  import { onDestroy, tick } from 'svelte'
  import Field from '../components/base/Field.svelte'
  import { isMessageKey, t } from '../i18n/index.svelte.ts'
  import { ApiError, type Params } from '../state/api.ts'
  import { featureItems, padItems, type ShortcutItem, type ShortcutSource } from './items.ts'
  import { keysLabel } from './keyboard.svelte.ts'
  import { heldOf, keysOf } from './keys.ts'
  import { recording } from './recording.svelte.ts'

  interface Props {
    host: ShortcutSource
    item: ShortcutItem
    /** 沒有時用項目的名稱。 */
    label?: string
  }

  let { host, item, label = item.name }: Props = $props()

  let keysButton = $state<HTMLButtonElement>()
  let isRecording = $state(false)
  /** 已經按著的組合鍵。 */
  let held = $state('')
  let problem = $state<string | null>(null)
  /** 按鍵已經有別的用途，等使用者決定。 */
  let conflict = $state.raw<{ keys: string; user: string } | null>(null)
  const user = $derived(conflict && [...featureItems(host), ...padItems(host)].find(({ id }) => id === conflict!.user))

  const text = $derived(
    isRecording ? (held ? `${held}+…` : t('shortcutPress')) : item.keys === null ? t('shortcutNone') : keysLabel(item.keys),
  )

  function record(on: boolean) {
    isRecording = recording.active = on
    // 已經在其他程式中有效的按鍵會先被攔下，等待時要停用才收得到
    host.request('shortcut.record', { on }).catch((error: unknown) => console.warn('無法暫停快捷鍵', error))
  }

  function start() {
    problem = null
    conflict = null
    held = ''
    record(true)
  }

  function stop() {
    if (isRecording) record(false)
  }
  onDestroy(stop)

  function onkeydown(event: KeyboardEvent) {
    if (!isRecording) return
    const keys = keysOf(event)
    // 照常移到下一個控制項，並結束等待
    if (keys === 'Tab' || keys === 'Shift+Tab') return
    event.preventDefault()
    event.stopPropagation()
    if (event.repeat) return
    held = heldOf(event)
    if (keys === null) return
    stop()
    if (keys !== 'Escape') void assign(keys)
  }

  function onkeyup(event: KeyboardEvent) {
    if (!isRecording) return
    event.preventDefault()
    held = heldOf(event)
  }

  async function change(change: Params<'shortcut.set'>) {
    problem = null
    conflict = null
    try {
      await host.request('shortcut.set', change)
    } catch (error) {
      if (!(error instanceof ApiError)) throw error
      const { code, target = 'unknown' } = error
      const reason = `shortcutProblem.${target}`
      if (code === 'conflict' && change.keys) conflict = { keys: change.keys, user: target }
      else problem = t(code !== 'invalidParams' ? 'editFailed' : isMessageKey(reason) ? reason : 'shortcutProblem.unknown')
    }
  }

  const assign = (keys: string | null, replace = false) => change({ id: item.id, keys, replace })

  async function setGlobal(input: HTMLInputElement) {
    await change({ id: item.id, global: input.checked })
    // 沒有改成時，要顯示原本的
    input.checked = item.global
  }

  /** 按下的按鈕接著會消失，焦點留在同一列。 */
  function settle(change?: () => void) {
    change?.()
    keysButton?.focus()
  }

  /** 只用鍵盤時，可以直接選擇要不要換。 */
  const focusChoice = (button: HTMLElement) => void tick().then(() => button.focus())
</script>

<div class="shortcut">
  <Field {label} note={item.fixed ? t('shortcutFixed') : undefined} group>
    <span class="line">
      {#if item.fixed}
        <kbd>{text}</kbd>
      {:else}
        {#if item.default !== null && item.keys !== item.default}
          {const restore = $derived(t('shortcutRestore', { keys: keysLabel(item.default) }))}
          <button type="button" class="small" title={restore} aria-label="{label} {restore}" onclick={() => settle(() => void assign(item.default))}>
            ↺
          </button>
        {/if}
        <button
          type="button"
          class={['keys', { recording: isRecording, none: item.keys === null }]}
          aria-label="{label} {text}"
          bind:this={keysButton}
          onclick={start}
          onblur={stop}
          {onkeydown}
          {onkeyup}
        >
          {text}
        </button>
        {#if item.keys !== null}
          <button
            type="button"
            class="small"
            title={t('shortcutClear')}
            aria-label="{label} {t('shortcutClear')}"
            onclick={() => settle(() => void assign(null))}
          >
            ✕
          </button>
        {:else}<span class="small"></span>{/if}
      {/if}
    </span>
  </Field>
  {#if item.keys !== null && !item.fixed}
    {const reason = $derived(item.blocked ?? item.problem)}
    <label>
      <input
        type="checkbox"
        aria-label="{label} {t('shortcutGlobal')}"
        checked={item.global}
        disabled={item.blocked !== null && !item.global}
        onchange={(event) => void setGlobal(event.currentTarget)}
      />
      {t('shortcutGlobal')}
    </label>
    {#if reason}
      <small class={{ problem: item.global }}>{#if item.global}{t('shortcutInactive')}{/if}{t(`shortcutProblem.${reason}`)}</small>
    {/if}
  {/if}
  <div role="status">
    {#if isRecording}<small>{t('shortcutPressHint')}</small>{/if}
    {#if problem}<small class="problem">{problem}</small>{/if}
    {#if conflict && user}
      <small class="problem">
        {t(user.fixed ? 'shortcutConflictFixed' : 'shortcutConflict', { keys: keysLabel(conflict.keys), name: user.name })}
      </small>
    {/if}
  </div>
  {#if conflict && user && !user.fixed}
    <div class="choices">
      <button type="button" {@attach focusChoice} onclick={() => settle(() => void assign(conflict!.keys, true))}>{t('shortcutReplace')}</button>
      <button type="button" onclick={() => settle(() => (conflict = null))}>{t('cancel')}</button>
    </div>
  {/if}
</div>

<style>
  .shortcut {
    --field-line: transparent;

    container: shortcut / inline-size;
    border-bottom: 1px solid var(--line);
  }

  .line {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  label {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-bottom: 8px;
    color: var(--dim);
    font-size: 12px;
  }

  input {
    flex: none;
    width: 16px;
    height: 16px;
    min-height: 0;
    margin: 0;
    accent-color: var(--live);
  }

  .keys {
    min-width: 112px;
    margin-block: 4px;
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

  /* 和其他列的按鍵對齊 */
  kbd {
    min-width: 112px;
    margin-right: 34px;
    color: var(--text);
    font: inherit;
    text-align: center;
  }

  .small {
    width: 30px;
    padding: 0;
  }

  /* 按鈕的側欄比較窄，很長的組合改成多行 */
  @container shortcut (max-width: 300px) {
    .keys {
      max-width: 118px;
    }
  }

  small {
    display: block;
    padding-bottom: 8px;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }

  .problem {
    color: var(--text);
  }

  .choices {
    display: flex;
    gap: 6px;
    padding-bottom: 10px;
  }
</style>

<script lang="ts">
  import { formatDb, parseDb } from '../layout/fader.ts'
  import { t } from '../i18n/index.svelte.ts'

  interface Props {
    label: string
    db: number | null
    /** 顯示在提示的第一行。 */
    note: string
    disabled: boolean
    onchange: (db: number) => void
  }

  let { label, db, note, disabled, onchange }: Props = $props()

  /** 使用者改過、還沒套用的內容；有值時不被讀回的音量蓋掉。 */
  let draft = $state<string | null>(null)

  const shown = $derived(db === null ? '—' : formatDb(db))

  /** 看不懂的內容不套用，直接還原成目前的音量。 */
  function commit() {
    const value = draft === null ? null : parseDb(draft)
    draft = null
    if (value !== null) onchange(value)
  }

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (event.key === 'Enter' && !event.isComposing) event.currentTarget.blur()
    if (event.key === 'Escape') {
      event.stopPropagation()
      draft = null
      event.currentTarget.blur()
    }
  }

  // 第一次點擊要全選，瀏覽器預設的 mousedown 會把選取範圍取消
  function onmousedown(event: MouseEvent & { currentTarget: HTMLInputElement }) {
    if (document.activeElement === event.currentTarget) return
    event.preventDefault()
    event.currentTarget.focus()
  }
</script>

<input
  class="level"
  type="text"
  inputmode="decimal"
  autocomplete="off"
  maxlength="8"
  title={[note, t('levelHint')].filter(Boolean).join('\n')}
  aria-label="{label} dB"
  value={draft ?? shown}
  {disabled}
  oninput={(event) => (draft = event.currentTarget.value)}
  onfocus={(event) => event.currentTarget.select()}
  onblur={commit}
  {onkeydown}
  {onmousedown}
/>

<style>
  .level {
    width: 100%;
    max-width: var(--level-width, 64px);
    min-height: 26px;
    padding: 0 2px;
    border-color: transparent;
    background: none;
    font-size: var(--level-size, 15px);
    font-weight: inherit;
    line-height: 1.5;
    text-align: var(--level-align, center);
    cursor: text;
  }

  .level:hover {
    border-color: var(--line);
  }

  .level:focus {
    border-color: var(--live);
    outline: 0;
    background: var(--groove);
  }

  @container strip (max-width: 50px) {
    .level {
      padding: 0;
      font-size: 13px;
    }
  }
</style>

<!-- 選全部推桿的樣式與改它的選項；外觀頁與插件頁共用，改的是同一份設定 -->
<script lang="ts">
  import Segmented from '../components/base/Segmented.svelte'
  import { locale, t } from '../i18n/index.svelte.ts'
  import { textOf } from '../layout/arranging.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { OptionValue, ReadyStyle } from '../style-plugins/api.ts'
  import StyleOptions from './StyleOptions.svelte'

  interface Props {
    panel: Panel
    /** 列出哪些樣式；目前使用的不一定在裡面。 */
    styles: readonly ReadyStyle[]
    /** 改選項前執行，可以先讓預覽換到看得出差別的狀態。 */
    onoption?: (key: string, value: OptionValue) => void
  }

  let { panel, styles, onoption }: Props = $props()

  /** 樣式超過這個數量時，並排的按鈕放不下。 */
  const MOST_BUTTONS = 5

  const current = $derived(styles.find(({ id }) => id === panel.style.id))
  const choices = $derived(styles.map(({ id, name }) => ({ value: id, label: textOf(name, locale.current) })))
</script>

<h3>{t('faderStyle')}</h3>
{#if choices.length <= MOST_BUTTONS}
  <Segmented label={t('faderStyle')} options={choices} value={current?.id ?? ''} onchange={panel.chooseStyle} />
{:else}
  <select aria-label={t('faderStyle')} value={current?.id ?? ''} onchange={(event) => panel.chooseStyle(event.currentTarget.value)}>
    <!-- 目前的樣式不在這份清單時，不能看起來像選了第一個 -->
    {#if !current}<option value="" disabled></option>{/if}
    {#each choices as { value, label } (value)}<option {value}>{label}</option>{/each}
  </select>
{/if}
{#if current}
  <StyleOptions
    style={current}
    options={panel.styleOptionsOf(current)}
    onoption={(key, value) => {
      onoption?.(key, value)
      panel.setStyleOption(key, value)
    }}
  />
{/if}

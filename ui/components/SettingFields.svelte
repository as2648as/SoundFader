<!-- 一組設定；裝置的設定頁，以及排法、樣式與小工具的選項共用。依其他設定目前的值，只列出有作用的 -->
<script lang="ts">
  import { shownOptions, type Measured } from '../layout/arranging.ts'
  import type { OptionShape, Say, SettingValue } from '../state/api.ts'
  import SettingField from './base/SettingField.svelte'

  interface Props {
    fields: readonly OptionShape[] | undefined
    /** 已經補上預設值。 */
    values: Readonly<Record<string, SettingValue>>
    say: (say: Say) => string
    /** 畫面上量到的推桿大小；看不到主畫面時沒有。 */
    measured?: Measured
    /** 調整數字的途中，先讓使用者看到效果；停下後才由 `onchange` 存。 */
    onpreview?: (id: string, value: number) => void
    onchange: (id: string, value: SettingValue) => void
  }

  let { fields, values, say, measured, onpreview, onchange }: Props = $props()
</script>

{#each shownOptions(fields, values) as field (field.id)}
  <SettingField {field} value={values[field.id]} {say} {measured} onpreview={onpreview && ((value) => onpreview(field.id, value))} onchange={(value) => onchange(field.id, value)} />
{/each}

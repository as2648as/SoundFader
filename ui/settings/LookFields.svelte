<!-- 疊在底色上的圖怎麼調整；每種來源都用同一組 -->
<script lang="ts">
  import RangeField from '../components/base/RangeField.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { Look } from '../state/api.ts'

  interface Props {
    look: Look
    /** 其他的由 Windows 決定，不能調整。 */
    dimOnly?: boolean
    onchange: (change: Partial<Look>) => void
  }

  let { look, dimOnly = false, onchange }: Props = $props()
</script>

{#if !dimOnly}
  <RangeField label={t('blur')} min={0} max={100} value={Math.round(look.blur)} onchange={(blur) => onchange({ blur })} />
{/if}
<RangeField label={t('dim')} min={20} max={100} unit="%" value={look.dim} onchange={(dim) => onchange({ dim })} />
{#if !dimOnly}
  <RangeField
    label={t('saturation')}
    min={0}
    max={200}
    unit="%"
    value={look.saturation}
    onchange={(saturation) => onchange({ saturation })}
  />
{/if}

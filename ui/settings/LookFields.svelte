<!-- 疊在底色上的圖怎麼調整；每種來源都用同一組 -->
<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { Look } from '../state/api.ts'
  import NumberBox from './parts/NumberBox.svelte'
  import Row from './parts/Row.svelte'

  interface Props {
    look: Look
    /** 其他的由 Windows 決定，不能調整。 */
    dimOnly?: boolean
    /** 顯示在壓暗的說明。 */
    note?: string
    disabled?: boolean
    onpreview: (change: Partial<Look>) => void
    onchange: (change: Partial<Look>) => void
  }

  let { look, dimOnly = false, note, disabled, onpreview, onchange }: Props = $props()
</script>

{#if !dimOnly}
  <Row title={t('blur')} {disabled}>
    <NumberBox label={t('blur')} min={0} max={100} value={Math.round(look.blur)} onpreview={(blur) => onpreview({ blur })} onchange={(blur) => onchange({ blur })} />
  </Row>
{/if}
<Row title={t('dim')} {note} {disabled}>
  <NumberBox label={t('dim')} min={20} max={100} unit="%" value={look.dim} onpreview={(dim) => onpreview({ dim })} onchange={(dim) => onchange({ dim })} />
</Row>
{#if !dimOnly}
  <Row title={t('saturation')} {disabled}>
    <NumberBox label={t('saturation')} min={0} max={200} unit="%" value={look.saturation} onpreview={(saturation) => onpreview({ saturation })} onchange={(saturation) => onchange({ saturation })} />
  </Row>
{/if}

<script lang="ts">
  import Field from '../components/base/Field.svelte'
  import NumberField from '../components/base/NumberField.svelte'
  import { t, type MessageKey } from '../i18n/index.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'

  let { panel }: { panel: Panel } = $props()

  /** 操作方式的說明：做什麼、結果是什麼。 */
  const FADERS: [MessageKey, MessageKey][] = [
    ['typeLevel', 'typeLevelDoes'],
    ['doubleClick', 'doubleClickDoes'],
  ]
  const EDITING: [MessageKey, MessageKey][] = [
    ['clickName', 'clickNameDoes'],
    ['dragDots', 'dragDotsDoes'],
    ['dragTab', 'dragDotsDoes'],
    ['clickCell', 'clickCellDoes'],
    ['dragPad', 'dragPadDoes'],
    ['dragCorner', 'dragCornerDoes'],
  ]
</script>

{#snippet explain(rows: [MessageKey, MessageKey][])}
  {#each rows as [action, result] (action)}<Field label={t(action)} group>{t(result)}</Field>{/each}
{/snippet}

<h3>{t('faders')}</h3>
<NumberField
  label={t('step')}
  min={0.1}
  max={6}
  value={panel.settings.step}
  unit="dB"
  onchange={(step) => panel.updateSettings({ step })}
/>
<NumberField
  label={t('fineStep')}
  min={0.1}
  max={6}
  value={panel.settings.fineStep}
  unit="dB"
  onchange={(fineStep) => panel.updateSettings({ fineStep })}
/>
{@render explain(FADERS)}
<h3>{t('whileEditing')}</h3>
{@render explain(EDITING)}

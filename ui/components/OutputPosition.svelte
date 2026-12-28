<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { Settings } from '../state/api.ts'
  import Segmented from './base/Segmented.svelte'

  interface Props {
    position: Settings['outputPosition']
    onchange: (position: Settings['outputPosition']) => void
  }

  let { position, onchange }: Props = $props()

  const POSITIONS = ['auto', 'top', 'left', 'right'] as const
</script>

<Segmented
  label={t('outputPosition')}
  options={POSITIONS.map((value) => ({ value, label: t(`outputPosition.${value}`) }))}
  value={position}
  {onchange}
  stretch
/>
<small>{t(`outputPosition.${position}.body`)}</small>

<style>
  small {
    display: block;
    margin-top: 8px;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }
</style>

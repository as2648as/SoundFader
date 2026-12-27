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

<div class="popup" data-popup role="group" aria-label={t('outputPosition')}>
  <div class="header">{t('outputPosition')}</div>
  <Segmented
    label={t('outputPosition')}
    options={POSITIONS.map((value) => ({ value, label: t(`outputPosition.${value}`) }))}
    value={position}
    {onchange}
    stretch
  />
  <small>{t(`outputPosition.${position}.body`)}</small>
</div>

<style>
  .popup {
    position: absolute;
    right: 10px;
    bottom: 49px;
    z-index: 15;
    width: min(300px, calc(100% - 20px));
    padding: 12px 14px;
    border: 1px solid var(--popup-line);
    border-radius: 9px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    font-size: 13px;
  }

  .header {
    margin-bottom: 6px;
  }

  small {
    display: block;
    margin-top: 8px;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }
</style>

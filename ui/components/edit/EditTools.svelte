<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Settings } from '../../state/api.ts'
  import Segmented from '../base/Segmented.svelte'

  interface Props {
    /** 總覽才能選每列幾組。 */
    overview: boolean
    vertical: boolean
    align: Settings['align']
    columns: Settings['columns']
    onalign: (align: Settings['align']) => void
    oncolumns: (columns: Settings['columns']) => void
    onadd: () => void
    ondone: () => void
  }

  let { overview, vertical, align, columns, onalign, oncolumns, onadd, ondone }: Props = $props()

  const ALIGN_PATHS = {
    left: 'M2 2v12M4.5 4.5H7v7H4.5zM9.5 4.5H12v7H9.5z',
    center: 'M8 1.5v13M3 4.5h2.5v7H3zM10.5 4.5H13v7h-2.5z',
    right: 'M14 2v12M4 4.5h2.5v7H4zM9 4.5h2.5v7H9z',
  }
  const AUTOMATIC = 'auto'
</script>

{#snippet picture(value: Settings['align'])}
  <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={ALIGN_PATHS[value]} /></svg>
{/snippet}

{#if overview}
  <select
    class="columns"
    title={t('columnsHint')}
    aria-label={t('columnsHint')}
    value={String(columns ?? AUTOMATIC)}
    onchange={(event) => {
      const { value } = event.currentTarget
      oncolumns(value === AUTOMATIC ? null : Number(value))
    }}
  >
    <option value={AUTOMATIC}>{t('columnsAuto')}</option>
    {#each [1, 2, 3, 4] as count (count)}<option value={String(count)}>{t('columnsCount', { count })}</option>{/each}
  </select>
{/if}
{#if vertical}
  <span class="align">
    <Segmented
      label={t('alignFaders')}
      options={[
        { value: 'left', label: t('alignFadersLeft') },
        { value: 'center', label: t('alignFadersCenter') },
        { value: 'right', label: t('alignFadersRight') },
      ]}
      value={align}
      onchange={onalign}
      icon={picture}
    />
  </span>
{/if}
<button type="button" title={t('addFader')} aria-label={t('addFader')} onclick={onadd}>
  ＋<span class="label">&nbsp;{t('addFader')}</span>
</button>
<button type="button" class="primary" onclick={ondone}>{t('done')}</button>

<style>
  .columns {
    /* 和「推桿高度」放在一起 */
    order: -1;
    width: 92px;
    min-height: 28px;
    padding: 0 6px;
    font-size: 12px;
  }

  .align {
    display: flex;
  }

  button {
    min-height: 28px;
    font-size: 12px;
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }

  @container panel (max-width: 720px) {
    .align,
    .label {
      display: none;
    }
  }

  @container panel (max-width: 520px) {
    .columns {
      display: none;
    }
  }
</style>

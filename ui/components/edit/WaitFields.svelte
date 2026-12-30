<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Fn } from '../../state/api.ts'
  import { MAX_WAIT } from '../../state/pad-rules.ts'
  import { unitOf } from '../../state/pad-texts.ts'
  import NumberInput from '../base/NumberInput.svelte'
  import Section from './Section.svelte'

  type Wait = Extract<Fn, { type: 'wait' }>

  let { fn, onchange }: { fn: Wait; onchange: (fn: Wait) => void } = $props()

  const UNITS = [
    [1, 'unit.second'],
    [60, 'unit.minute'],
    [3600, 'unit.hour'],
  ] as const

  /** 使用者選的單位；沒選過時用除得盡的最大單位。 */
  let chosen = $state<number | null>(null)
  const unit = $derived(chosen ?? unitOf(fn.seconds)[0])
  const count = $derived(Math.round((fn.seconds / unit) * 10) / 10)

  function save(value: number, of: number) {
    chosen = of
    onchange({ ...fn, seconds: Math.min(MAX_WAIT, Math.max(1, Math.round(value * of))) })
  }
</script>

<Section title={t('howLong')}>
  <div>
    <NumberInput label={t('howLong')} value={count} min={1} max={MAX_WAIT / unit} step={1} onchange={(value) => save(value, unit)} />
    <select aria-label={t('timeUnit')} value={String(unit)} onchange={(event) => save(count, Number(event.currentTarget.value))}>
      {#each UNITS as [size, name] (size)}<option value={String(size)}>{t(name)}</option>{/each}
    </select>
  </div>
  <small>{t('waitHint')}</small>
</Section>

<style>
  div {
    display: flex;
    gap: 6px;
  }

  select {
    flex: 1;
    min-width: 0;
  }
</style>

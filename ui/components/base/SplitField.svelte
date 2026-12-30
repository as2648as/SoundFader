<!-- 把一排編號切成幾段；按編號之間的符號切開或合併，按狀態改成指定或恢復自動。 -->
<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import { fix, partsOf, release, type Part } from '../../layout/split.ts'

  interface Props {
    label: string
    note?: string
    size: number
    auto: string | null
    value: string
    onchange: (value: string) => void
  }

  let { label, note, size, auto, value, onchange }: Props = $props()

  const parts = $derived(partsOf(size, auto, value))
  const STATES = { user: 'splitFixed', auto: 'splitAuto', unused: 'splitUnused' } as const

  const numbers = ({ first, last }: Part) => Array.from({ length: last - first + 1 }, (_, index) => first + index)

  const cut = ({ first, last }: Part, before: number) =>
    onchange(fix(value, [{ first, last: before }, { first: before + 1, last }]))
  const join = (part: Part, next: Part) => onchange(fix(value, [{ first: part.first, last: next.last }]))
  const toggle = (part: Part) => onchange(part.by === 'user' ? release(value, part.first) : fix(value, [part]))
</script>

<div class="split" role="group" aria-label={label}>
  <span>{label}{#if note}<small>{note}</small>{/if}</span>
  <button type="button" onclick={() => onchange('')}>{t('splitAgain')}</button>
  <div class="parts">
    {#each parts as part, index (part.first)}
      {const next = $derived(parts[index + 1])}
      <div class={['part', part.by]}>
        <div class="numbers">
          {#each numbers(part) as number (number)}
            {number}
            {#if number < part.last}
              <button
                type="button"
                class="edge"
                aria-label={t('splitCut', { before: number, after: number + 1 })}
                title={t('splitCut', { before: number, after: number + 1 })}
                onclick={() => cut(part, number)}>–</button>
            {/if}
          {/each}
        </div>
        <button type="button" class="state" aria-pressed={part.by === 'user'} onclick={() => toggle(part)}>
          {t(STATES[part.by])}
        </button>
      </div>
      {#if next}
        <button
          type="button"
          class="edge"
          aria-label={t('splitJoin', { before: part.last, after: next.first })}
          title={t('splitJoin', { before: part.last, after: next.first })}
          onclick={() => join(part, next)}>+</button>
      {/if}
    {/each}
  </div>
</div>

<style>
  .split {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 6px 20px;
    padding-block: 10px;
    border-bottom: 1px solid var(--field-line, var(--line));
  }

  small {
    display: block;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }

  .parts {
    display: flex;
    flex-wrap: wrap;
    grid-column: 1 / -1;
    align-items: center;
    gap: 6px 2px;
  }

  .part {
    display: grid;
    gap: 2px;
    justify-items: center;
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: 6px;
  }

  .unused {
    border-style: dashed;
    color: var(--dim);
  }

  .numbers {
    display: flex;
    align-items: center;
  }

  .edge,
  .state {
    min-height: 24px;
    padding: 0 6px;
    border: 0;
    background: none;
    color: var(--dim);
    font-size: 12px;
  }

  .state[aria-pressed='true'] {
    color: var(--live);
  }
</style>

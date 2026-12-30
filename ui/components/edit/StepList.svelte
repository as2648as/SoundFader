<!-- 依序執行的步驟，或從幾個裡選一個的選項 -->
<script lang="ts">
  import { tick } from 'svelte'
  import { t } from '../../i18n/index.svelte.ts'
  import type { Fn, Path, Problem } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import { moved, problemIn } from '../../state/pad-rules.ts'
  import Segmented from '../base/Segmented.svelte'
  import Section from './Section.svelte'

  type List = Extract<Fn, { type: 'sequence' | 'choose' }>

  interface Props {
    editor: Editor
    fn: List
    path: Path
    problems: Problem[]
    /** 改好後才有新的畫面，可以決定焦點。 */
    onchange: (fn: List) => Promise<unknown>
    onopen: (index: number) => void
    onadd: () => void
  }

  let { editor, fn, path, problems, onchange, onopen, onadd }: Props = $props()

  const { padTexts } = $derived(editor.host)

  const rows = $derived(
    fn.type === 'sequence'
      ? fn.steps.map((step) => ({ name: padTexts.title(step), note: padTexts.note(step) }))
      : fn.choices.map((choice) => ({ name: padTexts.choice(choice.name), note: padTexts.title(choice.function) })),
  )
  /** 從幾個裡選一個時，至少要有一個。 */
  const least = $derived(fn.type === 'choose' ? 1 : 0)

  let root: HTMLElement
  async function change(next: List, focus: number) {
    await onchange(next)
    await tick()
    const row = root?.querySelector<HTMLElement>(`[data-open="${focus}"]`) ?? root?.querySelector<HTMLElement>('[data-add]')
    row?.focus()
  }

  const arrange = (run: <T>(list: readonly T[]) => T[]): List =>
    fn.type === 'sequence' ? { ...fn, steps: run(fn.steps) } : { ...fn, choices: run(fn.choices) }

  const move = (from: number, to: number) => void change(arrange((list) => moved(list, from, to)), to)

  const remove = (index: number) =>
    void change(arrange((list) => list.filter((_, at) => at !== index)), Math.min(index, rows.length - 2))
</script>

{#if fn.type === 'choose'}
  <Section title={t('whenPressed')}>
    <Segmented
      stretch
      label={t('whenPressed')}
      options={[
        { value: 'menu', label: t('pickMenu') },
        { value: 'next', label: t('pickNext') },
      ]}
      value={fn.next ? 'next' : 'menu'}
      onchange={(how) => void onchange({ ...fn, next: how === 'next' })}
    />
  </Section>
{/if}
<Section title={t(fn.type === 'sequence' ? 'steps' : 'choices')}>
  <div bind:this={root}>
    {#if rows.length > 0}
      <ol class={{ numbered: fn.type === 'sequence' }}>
        {#each rows as { name, note }, index (index)}
          {const problem = $derived(problemIn(problems, [...path, index]))}
          <li class={{ bad: problem }}>
            <button type="button" class="open" data-open={index} onclick={() => onopen(index)}>
              <b>{name}</b>
              <small>{note}</small>
            </button>
            <button type="button" disabled={index === 0} aria-label={t('moveUpNamed', { name })} onclick={() => move(index, index - 1)}>↑</button>
            <button
              type="button"
              disabled={index === rows.length - 1}
              aria-label={t('moveDownNamed', { name })}
              onclick={() => move(index, index + 1)}>↓</button
            >
            <button type="button" disabled={rows.length <= least} aria-label={t('removeNamed', { name })} onclick={() => remove(index)}>✕</button>
            {#if problem}<small class="warning">{t(`problem.${problem}`)}</small>{/if}
          </li>
        {/each}
      </ol>
    {:else}
      <p>{t('noSteps')}</p>
    {/if}
    <button type="button" class="add" data-add onclick={onadd}>＋ {t(fn.type === 'sequence' ? 'addStep' : 'addChoice')}</button>
  </div>
</Section>

<style>
  ol {
    display: grid;
    gap: 5px;
    margin: 0;
    padding: 0;
    counter-reset: step;
    list-style: none;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: stretch;
    gap: 3px;
    min-width: 0;

    > button {
      flex: none;
      width: 28px;
      padding: 0;
    }

    > .open {
      flex: 1 1 0;
      min-width: 0;
      padding: 5px 8px;
      text-align: left;
    }
  }

  .open :is(b, small) {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    line-height: 1.35;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  b {
    font-size: 13px;
    font-weight: 600;
  }

  .numbered b::before {
    color: var(--dim);
    counter-increment: step;
    content: counter(step) '. ';
  }

  small,
  p {
    color: var(--dim);
    font-size: 12px;
  }

  p {
    margin: 0 0 8px;
  }

  .bad > .open {
    border-style: dashed;
    border-color: #ffb454;
  }

  .warning {
    flex: 1 0 100%;
    color: #ffd08a;
    line-height: 1.4;
  }

  .add {
    width: 100%;
    margin-top: 5px;
    border-style: dashed;
    color: var(--dim);

    &:is(:hover, :focus-visible) {
      color: var(--text);
    }
  }
</style>

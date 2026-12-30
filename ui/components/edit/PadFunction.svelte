<!-- 按鈕的功能：一次編輯一個，往裡面走時上方可以返回 -->
<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { t } from '../../i18n/index.svelte.ts'
  import { padItem } from '../../shortcuts/items.ts'
  import ShortcutField from '../../shortcuts/ShortcutField.svelte'
  import type { Fn, Pad, Path } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import { nextFree } from '../../layout/pads.ts'
  import { changeTo, functionAt, mustConfirm, EMPTY, problemIn, replaceAt } from '../../state/pad-rules.ts'
  import SwitchRow from '../base/SwitchRow.svelte'
  import TextInput from '../base/TextInput.svelte'
  import FunctionUses from './FunctionUses.svelte'
  import Section from './Section.svelte'
  import SetFields from './SetFields.svelte'
  import StepList from './StepList.svelte'
  import WaitFields from './WaitFields.svelte'

  let { editor, pad }: { editor: Editor; pad: Pad } = $props()

  const { padTexts, data } = $derived(editor.host)

  /** 已經送出、核心還沒確認的內容；接著的修改從它算起，連續改兩樣才不會蓋掉前一樣。 */
  let sent = $state.raw<Fn | null>(null)
  const whole = $derived(sent ?? pad.function)

  let wanted = $state.raw<Path>([])
  /** 正在選要換成什麼，或要加哪一步。 */
  let picking = $state<'change' | 'add' | null>(null)

  /** 復原或別處修改後，裡面的功能可能已經不在，這時退回還在的那一層。 */
  const path = $derived.by(() => {
    let end = wanted.length
    while (!functionAt(whole, wanted.slice(0, end))) end--
    return wanted.slice(0, end)
  })
  const fn = $derived(functionAt(whole, path)!)
  const parent = $derived(path.length > 0 ? functionAt(whole, path.slice(0, -1))! : null)
  const index = $derived(path.at(-1) ?? 0)
  /** 換了幾次；內容不同時，展開的項目等要重新開始。 */
  let replaced = $state(0)
  /** 編輯的是不是同一個功能，內容改變時仍是同一個。 */
  const place = $derived(`${path.join()} ${replaced}`)

  const question = $derived(
    parent === null ? t('askPressed') : parent.type === 'choose' ? t('askChoice') : t('askStep', { number: index + 1 }),
  )
  /** 裡面的問題標示在各自的那一項。 */
  const problem = $derived(
    problemIn(pad.problems.filter(({ at, item }) => at.length === path.length && item === null), path),
  )
  const required = $derived(mustConfirm(fn, data()))
  /** 複製到哪裡；按鈕區放不下時是 null。 */
  const copyPlace = $derived(nextFree(pad, Object.values(data().pads)))

  let root: HTMLElement
  /** 畫面換掉後焦點會不見，所以每次都指定要停在哪裡。 */
  async function focus(selector: string) {
    await tick()
    root?.querySelector<HTMLElement>(selector)?.focus()
  }
  onMount(() => {
    // 剛新增時，原本的焦點已經和新增的畫面一起消失
    if (document.activeElement === document.body) void focus('[data-now]')
  })

  async function save(at: Path, next: Fn): Promise<boolean> {
    const changed = replaceAt(whole, at, next)
    sent = changed
    const result = await editor.updatePad(pad.id, { function: changed })
    if (sent === changed) sent = null
    return result !== null
  }
  const change = (next: Fn) => save(path, next)

  function open(inside: number) {
    wanted = [...path, inside]
    picking = null
    void focus('[data-back]')
  }

  function back() {
    const from = index
    wanted = path.slice(0, -1)
    picking = null
    void focus(`[data-open="${from}"]`)
  }

  function pick(kind: 'change' | 'add') {
    picking = kind
    void focus('[data-use]')
  }

  function cancel() {
    const selector = picking === 'add' ? '[data-add]' : '[data-now]'
    picking = null
    void focus(selector)
  }

  async function use(next: Fn) {
    const current = fn
    if (picking === 'add' && current.type === 'sequence') {
      if (await save(path, { ...current, steps: [...current.steps, next] })) open(current.steps.length)
      return
    }
    const names = [t('optionNumber', { number: 1 }), t('optionNumber', { number: 2 })] as const
    if (!(await save(path, changeTo(current, next, names)))) return
    picking = null
    replaced++
    void focus('[data-now]')
  }

  async function addChoice() {
    if (fn.type !== 'choose') return
    const { length } = fn.choices
    const added = { name: t('optionNumber', { number: length + 1 }), function: EMPTY }
    if (await save(path, { ...fn, choices: [...fn.choices, added] })) open(length)
  }

  function rename(name: string) {
    if (parent?.type === 'choose') void save(path.slice(0, -1), { ...parent, choices: parent.choices.with(index, { ...parent.choices[index], name }) })
  }
</script>

<div class="function" bind:this={root}>
  {#if parent}
    <button type="button" class="back" data-back onclick={back}>
      <span aria-hidden="true">‹</span>
      {path.length > 1 ? padTexts.title(parent) : pad.text.trim() || t('name.untitled')}
    </button>
  {/if}
  {#if picking}
    <Section title={picking === 'add' ? t('askNewStep') : question}>
      <FunctionUses {editor} onuse={(next) => void use(next)} />
      <button type="button" class="cancel" onclick={cancel}>{t('cancel')}</button>
    </Section>
  {:else}
    {#if parent?.type === 'choose'}
      <Section title={t('choiceName')}>
        {#key place}
          <TextInput label={t('choiceName')} value={parent.choices[index].name} placeholder={t('name.untitled')} oninput={rename} />
        {/key}
      </Section>
    {/if}
    <Section title={question}>
      <button type="button" class="now" data-now onclick={() => pick('change')}>
        <b>{padTexts.title(fn)}</b>
        {#if padTexts.note(fn)}<small>{padTexts.note(fn)}</small>{/if}
        <span>{t('changeFunction')}</span>
      </button>
      {#if problem}<p class="warning">{t(`problem.${problem}`)}</p>{/if}
    </Section>
    {#key place}
      {#if fn.type === 'set'}
        <SetFields
          {editor}
          {fn}
          missing={pad.problems.filter(({ at, item }) => item !== null && at.join() === path.join()).map(({ item }) => item!)}
          onchange={change}
        />
      {:else if fn.type === 'wait'}
        <WaitFields {fn} onchange={change} />
      {:else if fn.type !== 'command'}
        <StepList {editor} {fn} {path} problems={pad.problems} onchange={change} onopen={open} onadd={() => (fn.type === 'choose' ? void addChoice() : pick('add'))} />
      {/if}
    {/key}
    <div class="confirm">
      <SwitchRow
        label={t('askConfirm')}
        checked={fn.confirm === true || required !== null}
        disabled={required !== null}
        onchange={(confirm) => void change({ ...fn, confirm })}
      />
      {#if required}<small>{t(required === 'risky' ? 'confirmRisky' : 'confirmInside')}</small>{/if}
    </div>
    {#if !parent}
      <ShortcutField host={editor.host} item={padItem(pad)} label={t('shortcut')} />
      <div class="whole">
        <button type="button" disabled={!copyPlace} onclick={() => void editor.addPad({ ...copyPlace!, text: pad.text, style: pad.style, function: whole })}>
          {t('copyPad')}
        </button>
        <button type="button" onclick={() => void editor.removePad(pad, pad.text.trim() || t('name.untitled'))}>
          {t('removePad')}
        </button>
      </div>
      {#if !copyPlace}<p class="full">{t('noRoomToCopy')}</p>{/if}
    {/if}
  {/if}
</div>

<style>
  .function {
    margin-top: var(--section-gap, 26px);
  }

  .back {
    display: block;
    max-width: 100%;
    margin-bottom: 10px;
    padding: 2px 10px 2px 6px;
    border: 0;
    background: none;
    color: var(--live);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 返回與它下面的問題是同一組 */
  .back + :global(section) {
    margin-top: 0 !important;
  }

  .now {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 2px 8px;
    width: 100%;
    padding: 8px 10px;
    border-color: var(--live);
    text-align: left;

    b {
      grid-column: 1;
      font-weight: 600;
      line-height: 1.35;
      overflow-wrap: anywhere;
    }

    small {
      display: -webkit-box;
      grid-column: 1;
      -webkit-box-orient: vertical;
      -webkit-line-clamp: 3;
      line-clamp: 3;
      color: var(--dim);
      font-size: 12px;
      line-height: 1.35;
      overflow: hidden;
      overflow-wrap: anywhere;
    }

    span {
      grid-area: 1 / 2 / 3 / 3;
      color: var(--live);
      font-size: 12px;
    }
  }

  .warning {
    margin: 6px 0 0;
    color: #ffd08a;
    font-size: 12px;
    line-height: 1.4;
  }

  .cancel {
    margin-top: 12px;
  }

  .confirm {
    margin-top: 18px;
    border-top: 1px solid var(--line);

    > :global(.field) {
      border-bottom: 0;
    }

    small {
      display: block;
      color: var(--dim);
      font-size: 12px;
      line-height: 1.45;
    }
  }

  .whole {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: var(--section-gap, 26px);
  }

  .full {
    margin: 6px 0 0;
    color: var(--dim);
    font-size: 12px;
    line-height: 1.4;
  }
</style>

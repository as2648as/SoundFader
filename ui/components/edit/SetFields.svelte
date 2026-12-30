<!-- 要調整什麼，以及維持到什麼時候 -->
<script lang="ts">
  import { tick } from 'svelte'
  import { t } from '../../i18n/index.svelte.ts'
  import type { Fn, Item } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import { optionsFor, usableItems } from '../../state/pad-rules.ts'
  import ItemFields from './ItemFields.svelte'
  import Section from './Section.svelte'

  type Set = Extract<Fn, { type: 'set' }>

  interface Props {
    editor: Editor
    fn: Set
    /** 找不到對象的是第幾項。 */
    missing: number[]
    /** 改好後才有新的畫面，可以決定焦點。 */
    onchange: (fn: Set) => Promise<unknown>
  }

  let { editor, fn, missing, onchange }: Props = $props()

  /** 超過這麼多項時，先只列出前幾項。 */
  const MANY = 6
  const FEW = 4
  const UNTIL = ['stay', 'press', 'release'] as const

  const { host } = $derived(editor)
  const data = $derived(host.data())
  const { padTexts } = $derived(host)

  let opened = $state<number | null>(null)
  let showsAll = $state(false)
  const isCut = $derived(fn.items.length > MANY && !showsAll)
  const items = $derived(isCut ? fn.items.slice(0, FEW) : fn.items)

  const options = $derived(Object.values(data.options).filter((option) => usableItems(option).length > 0))
  const switches = $derived(Object.values(data.switches))

  let root: HTMLElement
  async function focus(index: number) {
    await tick()
    const item = root?.querySelector<HTMLElement>(`[data-item-row="${index}"]`) ?? root?.querySelector<HTMLElement>('[data-add]')
    item?.focus()
  }

  async function add(item: Item | null) {
    if (!item) return
    const index = fn.items.length
    opened = index
    showsAll = true
    await onchange({ ...fn, items: [...fn.items, item] })
    void focus(index)
  }

  /** 先帶入目前輸出還沒有列出的推桿，總輸出優先。 */
  function newFader(): Item | null {
    const used = new Set(fn.items.flatMap((item) => ('faders' in item ? item.faders : [])))
    const shown = (data.groups[host.shownGroup() ?? '']?.faders ?? []).map((id) => data.faders[id])
    const usable = [...shown.toSorted((a, b) => Number(b.master) - Number(a.master)), ...Object.values(data.faders)].filter(
      ({ listed, mute }) => listed && mute !== null,
    )
    const fader = usable.find(({ id }) => !used.has(id)) ?? usable[0]
    return fader ? { faders: [fader.id], mute: true } : null
  }

  function newOption(): Item | null {
    const option = optionsFor(data, host.shownGroup())[0] ?? options[0]
    return option ? { option: option.id, item: option.value ?? usableItems(option)[0].id } : null
  }

  async function remove(index: number) {
    const last = fn.items.length - 2
    opened = null
    await onchange({ ...fn, items: fn.items.filter((_, at) => at !== index) })
    void focus(Math.min(index, last))
  }

  function capture() {
    opened = null
    showsAll = false
    void onchange({ ...fn, capture: true })
  }
</script>

<Section title={t('setItems')}>
  <div bind:this={root}>
    {#if items.length > 0}
      <ul>
        {#each items as item, index (index)}
          {const [name, bad] = $derived([padTexts.itemName(item), missing.includes(index)])}
          <li class={{ bad, opened: opened === index }}>
            <button
              type="button"
              class="open"
              data-item-row={index}
              aria-expanded={opened === index}
              onclick={() => (opened = opened === index ? null : index)}
            >
              <b>{name}</b>
              <small>{padTexts.itemValue(item)}</small>
            </button>
            <button type="button" aria-label={t('removeNamed', { name })} onclick={() => void remove(index)}>✕</button>
            {#if opened === index}
              <ItemFields {editor} {item} {bad} onchange={(next) => void onchange({ ...fn, items: fn.items.with(index, next) })} />
            {/if}
          </li>
        {/each}
      </ul>
    {:else}
      <p>{t('noItems')}</p>
    {/if}
    {#if isCut}
      <button
        type="button"
        class="add"
        onclick={() => {
          showsAll = true
          void focus(FEW)
        }}>{t('showAll', { count: fn.items.length })}</button
      >
    {/if}
    <button type="button" class="add" data-add onclick={() => void add(newFader())}>＋ {t('addFaderItem')}</button>
    {#if options.length > 0}<button type="button" class="add" onclick={() => void add(newOption())}>＋ {t('addOptionItem')}</button>{/if}
    {#if switches.length > 0}
      <button type="button" class="add" onclick={() => void add({ switch: switches[0].id, on: true })}>＋ {t('addSwitchItem')}</button>
    {/if}
    <button type="button" class="add" onclick={capture}>{t(fn.items.length > 0 ? 'captureAll' : 'use.capture')}</button>
  </div>
</Section>
<Section title={t('afterPress')}>
  <div class="until" role="group" aria-label={t('afterPress')}>
    {#each UNTIL as until (until)}
      <button type="button" aria-pressed={fn.until === until} onclick={() => void onchange({ ...fn, until })}>{t(`function.until.${until}`)}</button>
    {/each}
  </div>
  {#if fn.until !== 'stay'}<small>{t('untilHint')}</small>{/if}
</Section>

<style>
  ul,
  .until {
    display: grid;
    gap: 5px;
    margin: 0;
    padding: 0;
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

  .open small,
  p {
    color: var(--dim);
    font-size: 12px;
  }

  p {
    margin: 0 0 8px;
  }

  .opened > .open {
    border-color: var(--live);
  }

  .bad > .open {
    border-style: dashed;
    border-color: #ffb454;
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

  .until {
    gap: 4px;

    button {
      text-align: left;
    }

    button[aria-pressed='true'] {
      border-color: var(--live);
      box-shadow: inset 0 0 0 1px var(--live);
    }
  }
</style>

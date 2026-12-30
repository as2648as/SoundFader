<script lang="ts">
  import { untrack, type Snippet } from 'svelte'
  import type { MenuItem, MenuView } from '../../state/view.ts'
  import { pressing } from '../pressing.ts'
  import OptionSymbol from './OptionSymbol.svelte'

  interface Props {
    label: string
    sections: MenuView['sections']
    header?: Snippet
    /** 開啟時停在這一項。 */
    initial?: string | null
    /** 要在下方顯示說明的項目。 */
    explained?: string | null
    onchoose?: (id: string) => void
    /** 按下時就執行並通知放開，用來代替 `onchoose`。 */
    press?: { down: (id: string) => boolean; up: () => void }
  }

  let { label, sections, header, initial = null, explained = null, onchoose, press }: Props = $props()

  const uid = $props.id()

  const ROLES = { radio: 'menuitemradio', check: 'menuitemcheckbox', box: 'menuitemcheckbox', action: 'menuitem', back: 'menuitem' } as const

  const pressItem = pressing({ down: (item) => press!.down(item.dataset.item!), up: () => press!.up() })

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLElement }) {
    const items = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('button:enabled')]
    const current = items.indexOf(document.activeElement as HTMLButtonElement)
    const next = {
      ArrowDown: (current + 1) % items.length,
      ArrowUp: (current - 1 + items.length) % items.length,
      Home: 0,
      End: items.length - 1,
    }[event.key]
    if (next === undefined) return
    event.preventDefault()
    items[next].focus()
  }

  /** 開啟時停在目前的選項，沒有時停在第一項。只有單選的選單才跳到選中的項目。 */
  function focusFirst(menu: HTMLElement) {
    // 只在開啟時執行，內容更新時不能把焦點搶回來
    const radioOnly = untrack(() => sections.every(({ items }) => items.every((item) => item.kind === 'radio')))
    const wanted = untrack(() => initial) && menu.querySelector<HTMLElement>(`[data-item="${CSS.escape(initial!)}"]:enabled`)
    if (wanted) return wanted.focus({ preventScroll: true })
    const checked = radioOnly ? menu.querySelector<HTMLElement>('[aria-checked=true]:enabled') : null
    ;(checked ?? menu.querySelector<HTMLElement>('button:enabled'))?.focus({ preventScroll: true })
  }
</script>

{#snippet entry(item: MenuItem)}
  <button
    type="button"
    role={ROLES[item.kind]}
    aria-checked={item.kind === 'action' || item.kind === 'back' ? undefined : item.checked}
    aria-haspopup={item.page ? 'menu' : undefined}
    tabindex="-1"
    disabled={!item.enabled}
    data-item={item.id}
    aria-describedby={item.mark && item.id === explained ? `${uid}-mark` : undefined}
    class={{ armed: item.armed }}
    onclick={press ? undefined : () => onchoose?.(item.id)}
    {@attach press && pressItem}
  >
    <i class={item.kind}></i>
    <OptionSymbol image={item.symbol} />
    {#if item.mark || item.detail || item.value !== undefined}
      <span>{item.label}{#if item.detail}<small>{item.detail}</small>{/if}</span>
    {:else}
      {item.label}
    {/if}
    {#if item.note}<small>{item.note}</small>{/if}
    {#if item.value !== undefined}
      <em title={item.value}>{item.value}</em>
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M4 2.5 8 6l-4 3.5" /></svg>
    {/if}
    {#if item.mark}<b>{item.mark.label}</b>{/if}
  </button>
  {#if item.mark && item.id === explained}
    {const { body, action } = $derived(item.mark)}
    <div class="mark" {@attach (note) => note.scrollIntoView({ block: 'nearest' })}>
      <p id="{uid}-mark" role="status">{body}</p>
      {#if action}
        <button type="button" role="menuitem" tabindex="-1" onclick={() => onchoose?.(action.id)}>{action.label}</button>
      {/if}
    </div>
  {/if}
{/snippet}

<div class="menu" role="menu" tabindex="-1" aria-label={label} {onkeydown} {@attach focusFirst}>
  {@render header?.()}
  {#each sections as { heading, items }, index}
    {#if heading}
      <div class="heading">{heading.text} <small>{heading.source}</small></div>
    {:else if index > 0}
      <hr />
    {/if}
    {#each items as item (item.id)}{@render entry(item)}{/each}
  {/each}
</div>

<style>
  .menu {
    display: grid;
    /* 不換行的值不能撐寬選單 */
    grid-template-columns: minmax(0, 1fr);
    /* 太高時捲動，不壓縮有兩行的項目 */
    grid-auto-rows: max-content;
    gap: var(--menu-gap, 0);
    padding: 5px;
    border: 1px solid var(--popup-line);
    border-radius: 9px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    font-size: var(--menu-size, 13px);
    overflow: auto;
  }

  button {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: var(--menu-item, 30px);
    padding: var(--menu-padding, 4px 10px 4px 6px);
    border: 0;
    background: none;
    text-align: left;

    &:is(:hover, :focus-visible) {
      background: var(--popup-hover);
    }

    &:focus-visible {
      outline-offset: -2px;
    }
  }

  .armed {
    background: #6b4a12;
    color: #fff;
  }

  span {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;

    small {
      margin-top: 2px;
      line-height: 1.35;
    }
  }

  /* 目前的值；太長時省略，名稱才有空間 */
  em {
    flex: 0 1 auto;
    max-width: 55%;
    overflow: hidden;
    color: var(--dim);
    font-style: normal;
    text-align: right;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  svg {
    flex: none;
    margin-right: -4px;
    fill: none;
    stroke: var(--dim);
    stroke-width: 1.5;
  }

  b {
    flex: none;
    padding: 0 6px;
    border: 1px solid color-mix(in srgb, var(--solo) 45%, transparent);
    border-radius: 5px;
    color: var(--solo);
    font-size: 12px;
    font-weight: 400;
  }

  .mark {
    margin: 2px 8px 6px 28px;
    padding: 8px 10px;
    border-radius: 6px;
    background: rgb(0 0 0 / 0.3);
    color: var(--dim);

    p {
      margin: 0;
    }

    button {
      margin-top: 6px;
      padding: 4px 10px;
      border: 1px solid var(--popup-line);
    }
  }

  small {
    display: block;
    color: var(--dim);
    font-size: 12px;
    line-height: 1;
  }

  i {
    flex: none;
    width: 8px;
    height: 8px;
    margin: 0 3px;
    border-radius: 50%;
  }

  [aria-checked='true'] .radio {
    background: var(--live);
  }

  [aria-checked='true'] .check {
    width: 9px;
    height: 5px;
    margin: 0 3px 3px 2px;
    border: solid var(--live);
    border-width: 0 0 2px 2px;
    border-radius: 0;
    rotate: -45deg;
  }

  .back {
    border: solid var(--dim);
    border-width: 0 0 1.5px 1.5px;
    border-radius: 0;
    rotate: 45deg;
  }

  .box {
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    margin: 0 2px;
    border: 1px solid var(--dim);
    border-radius: 4px;
  }

  [aria-checked='true'] .box {
    border-color: var(--live);
    background: var(--live);

    &::after {
      width: 8px;
      height: 4px;
      margin-bottom: 3px;
      border: solid var(--on-live);
      border-width: 0 0 2px 2px;
      rotate: -45deg;
      content: '';
    }
  }

  button > :global(.symbol) {
    margin-right: -2px;
    color: var(--dim);
  }

  .heading {
    margin-top: 4px;
    padding: 6px 10px 3px;
    border-top: 1px solid var(--line);
    color: var(--dim);
    font-size: 12px;

    small {
      display: inline;
      opacity: 0.7;
    }
  }

  hr {
    width: 100%;
    margin: 4px 0;
    border: 0;
    border-top: 1px solid var(--line);
  }
</style>

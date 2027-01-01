<script lang="ts" module>
  /** 這次開啟程式後，清單是不是第一次出現。 */
  let isFirst = true
</script>

<script lang="ts">
  import { tick, untrack } from 'svelte'
  import type { ViewProps } from '../../../ui/layout-plugins/view.ts'
  import Main from '../shared/Main.svelte'
  import { sectionsOf } from '../shared/sections.ts'
  import { say, TEXTS } from '../shared/texts.ts'
  import Edge from '../../../ui/layout-plugins/kit/Edge.svelte'
  import Beside from './Beside.svelte'
  import { LIST_WIDTH, listWidth, stepListWidth } from './list-width.ts'
  import Row from './Row.svelte'
  import SectionTitle from './SectionTitle.svelte'
  import { besideFor, pinnedIn, pinToggled, readSaved, shownIn, toggled, writeSaved, type Saved } from './shown.ts'

  let { host, options }: ViewProps = $props()

  let panelWidth = $state<number>()
  /** 正在拖曳清單的邊線。 */
  let preview = $state<number | null>(null)
  /** 按 Tab 會走到哪一列；沒有時是選到的那一列。 */
  let current = $state<string | null>(null)
  let list = $state<HTMLElement>()
  let layout: HTMLElement
  /** 釘選時，在清單旁邊浮出的輸出。 */
  let beside = $state<string | null>(null)

  const saved = $derived(readSaved(host.data))
  /** 釘在主畫面上的；名單裡的都不存在時是空的，照沒有釘選處理。 */
  const pinned = $derived(options.pinned === true ? pinnedIn(host.groups, saved) : [])
  const shown = $derived(pinned.length > 0 ? pinned : shownIn(host.groups, host.selected, saved))
  const floating = $derived(pinned.length > 0 && !shown.includes(beside!) ? host.groups.find(({ id }) => id === beside) : undefined)
  const side = $derived(options.side === 'right' ? 'right' : 'left')
  const fit = (wanted: number) => listWidth(wanted, panelWidth!)
  const width = $derived(panelWidth === undefined ? null : (preview ?? fit(options.listWidth as number)))

  const sections = $derived.by(() => {
    const all = sectionsOf(host.groups)
    return all.map((section) => {
      const isFolded = all.length > 1 && saved.folded.includes(section.id)
      // 收合只是少列幾個，正在顯示的一定留著
      const rows = section.outputs.filter(({ id }) => !isFolded || shown.includes(id) || id === floating?.id)
      return { ...section, isFolded, rows, concealed: section.outputs.filter((group) => !rows.includes(group)) }
    })
  })
  const rows = $derived(sections.flatMap((section) => section.rows.map(({ id }) => id)))
  const reachable = $derived(current !== null && rows.includes(current) ? current : host.selected)

  // 主程式不記得上次選到哪一個，同時顯示的從第一個開始選，才不會多出別的
  $effect(() => {
    if (!isFirst || host.groups.length === 0) return
    isFirst = false
    // 第一次繪製途中改變選到的輸出，已經算好的內容不會跟著更新，所以等這次繪製結束
    void tick().then(() => {
      const [first] = host.groups
      const open = host.groups.find(({ id }) => saved.open.includes(id))
      if (open && host.selected === first.id && !saved.open.includes(first.id)) host.select(open.id)
    })
  })

  // 從訊息跳過來、右鍵選單的「編輯…」與復原也會改變選到的輸出，所以在這裡決定要不要浮出
  let selected = untrack(() => host.selected)
  $effect(() => {
    const before = selected
    selected = host.selected
    if (before === selected) return
    untrack(() => (beside = pinned.length > 0 ? besideFor(host.groups, shown, before, selected) : null))
  })

  // 打開時釘住目前看到的。在設定頁打開時清單還沒出現，所以也看名單是不是空的
  let wasPinned = untrack(() => options.pinned === true)
  $effect(() => {
    const isPinned = options.pinned === true
    const isTurned = isPinned !== wasPinned
    wasPinned = isPinned
    untrack(() => {
      if (isPinned && (isTurned || saved.open.length === 0)) save({ open: shownIn(host.groups, host.selected, saved) })
      if (isPinned || !isTurned) return
      beside = null
      // 關閉後主畫面維持原樣，只看一個時才不會突然換掉
      const [first] = pinnedIn(host.groups, saved)
      if (first !== undefined && !saved.open.includes(host.selected!)) host.select(first)
    })
  })

  function save(change: Partial<Saved>) {
    const next = writeSaved({ ...saved, ...change })
    if (JSON.stringify(next) !== JSON.stringify(writeSaved(saved))) host.save(next)
  }

  /** 點清單的一列。已經在旁邊浮出時收起，空間小時不必去找別的地方點。 */
  function press(id: string) {
    if (floating?.id === id) dismiss()
    else pick(id)
  }

  /** 顯示一個輸出。沒有釘選時只看這一個。 */
  function pick(id: string) {
    if (options.pinned !== true) save({ open: [] })
    host.select(id)
    if (pinned.length === 0) return
    // 選到的沒有改變時也要能再打開
    beside = shown.includes(id) ? null : id
    if (beside === null) host.reveal(id)
  }

  function toggle(id: string) {
    if (host.selected === null) return
    if (options.pinned === true) return void pin(id)
    const next = toggled(shown, host.selected, id)
    save({ open: next.open })
    if (next.selected !== host.selected) host.select(next.selected)
  }

  /** 加進釘選或拿掉；只剩一個時不能拿掉。 */
  async function pin(id: string) {
    const open = pinToggled(saved, shown, id)
    const [first] = pinnedIn(host.groups, { open })
    if (first === undefined) return
    save({ open })
    if (!open.includes(id)) {
      if (host.selected === id) host.select(first)
      return
    }
    // 卡片移到主畫面後才找得到
    await tick()
    host.reveal(id)
  }

  /** 收起浮出的卡片。選到的不變，清單才不會捲回別的地方。 */
  function dismiss(back = false) {
    const id = beside
    const hadFocus = layout.querySelector('[data-beside]')?.contains(document.activeElement)
    beside = null
    if (back && hadFocus) nameOf(id!)?.focus({ preventScroll: true })
  }

  /** 點主畫面就收起，同一下仍然有作用，例如直接拖動推桿。編輯版面的側欄不算。 */
  function onpointerdown({ target }: PointerEvent) {
    if (floating && (target as Element).closest('main')) dismiss()
  }

  /** 有選單開著時由主程式先關閉選單。 */
  function onkeydown(event: KeyboardEvent) {
    if (!floating || event.key !== 'Escape' || event.defaultPrevented) return
    if (event.target !== document.body && !layout.contains(event.target as Node)) return
    event.preventDefault()
    dismiss(true)
  }

  const nameOf = (id: string) => list?.querySelector<HTMLElement>(`[data-name="${CSS.escape(id)}"]`)

  const fold = (id: string) =>
    save({ folded: saved.folded.includes(id) ? saved.folded.filter((other) => other !== id) : [...saved.folded, id] })

  /** 移到上一列或下一列，並顯示那一個；不會收起。 */
  function step(id: string, by: -1 | 1) {
    const next = rows[(rows.indexOf(id) + by + rows.length) % rows.length]
    nameOf(next)?.focus()
    pick(next)
  }

  /** 選到的換了，或大小改變時，把它捲進看得見的位置。 */
  function follow(element: HTMLElement) {
    const selected = host.selected
    if (selected === null) return
    const observer = new ResizeObserver(() =>
      element.querySelector(`[data-output="${CSS.escape(selected)}"]`)?.scrollIntoView({ block: 'nearest' }),
    )
    observer.observe(element)
    return () => observer.disconnect()
  }

  /** 推桿所在的輸出還沒畫好時也由這裡顯示，主程式不必換成備用的排法。 */
  export const reveal = (id: string): boolean => id in host.faders

  export function act(key: string, id?: string) {
    if (id !== undefined && can(key, id)) toggle(id)
  }

  export function can(key: string, id?: string): boolean {
    if (id === undefined) return false
    return key === 'show' ? !shown.includes(id) : shown.includes(id) && shown.length > 1
  }
</script>

<svelte:document {onkeydown} />

<!-- 只是收起浮出的卡片，鍵盤按 Esc -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class={['layout', { reversed: side === 'right' }]} bind:this={layout} bind:clientWidth={panelWidth} onpointerdowncapture={onpointerdown}>
  {#if width !== null && host.groups.length > 0}
    <div
      class="list"
      role="group"
      data-tour="outputs"
      aria-label={say(TEXTS.chooseOutput, host.language)}
      style:width="{width}px"
      bind:this={list}
      {@attach follow}
    >
      {#each sections as { id, name, rows, concealed, isFolded }, index (id)}
        {#if index > 0}<span class="line"></span>{/if}
        {#if sections.length > 1}
          <SectionTitle {host} {name} {concealed} {isFolded} ontoggle={() => fold(id)} />
        {/if}
        <div class="section">
          {#each rows as group (group.id)}
            {const isShown = $derived(shown.includes(group.id))}
            <Row
              {host}
              {group}
              {isShown}
              isReachable={group.id === reachable}
              onfocus={() => (current = group.id)}
              isFloating={pinned.length > 0 && !isShown ? group.id === floating?.id : undefined}
              onselect={() => press(group.id)}
              onstep={(by) => step(group.id, by)}
              ontoggle={isShown && shown.length < 2 ? undefined : () => toggle(group.id)}
            />
          {/each}
        </div>
      {/each}
    </div>
    {#if floating && list}
      {#key `${floating.id} ${side}`}<Beside {host} group={floating} {list} {side} onclose={() => dismiss(true)} />{/key}
    {/if}
    <Edge
      label={say(TEXTS.resizeList, host.language)}
      min={LIST_WIDTH.icons}
      max={LIST_WIDTH.max}
      value={width}
      grows={side === 'left' ? 'right' : 'left'}
      measure={() => width}
      step={(by) => stepListWidth(width, by)}
      onpreview={(to) => (preview = to === null ? null : fit(to))}
      onchange={(to) => host.setOption('listWidth', to)}
      onreset={() => host.setOption('listWidth', LIST_WIDTH.initial)}
    />
  {/if}
  <Main {host} {options} {shown} onclose={toggle} />
</div>

<style>
  .layout {
    position: relative;
    display: flex;
    flex: 1;

    &.reversed {
      flex-direction: row-reverse;
    }
  }

  .list {
    container: list / inline-size;
    flex: none;
    padding: 8px 6px;
    overflow: hidden auto;
    scrollbar-width: none;
  }

  .section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 2px;
  }

  .line {
    display: block;
    margin: 8px 0;
    border-top: 1px dashed color-mix(in srgb, var(--text) 34%, transparent);
  }
</style>

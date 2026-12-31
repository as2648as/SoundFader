<script lang="ts" module>
  /** 這次開啟程式後，清單是不是第一次出現。 */
  let isFirst = true
</script>

<script lang="ts">
  import { tick } from 'svelte'
  import type { ViewProps } from '../../../ui/layout-plugins/view.ts'
  import Main from '../shared/Main.svelte'
  import { sectionsOf } from '../shared/sections.ts'
  import { say, TEXTS } from '../shared/texts.ts'
  import Edge from '../../../ui/layout-plugins/kit/Edge.svelte'
  import { LIST_WIDTH, listWidth, stepListWidth } from './list-width.ts'
  import Row from './Row.svelte'
  import SectionTitle from './SectionTitle.svelte'
  import { readSaved, shownIn, toggled, writeSaved, type Saved } from './shown.ts'

  let { host, options }: ViewProps = $props()

  let panelWidth = $state<number>()
  /** 正在拖曳清單的邊線。 */
  let preview = $state<number | null>(null)
  /** 按 Tab 會走到哪一列；沒有時是選到的那一列。 */
  let current = $state<string | null>(null)
  let list = $state<HTMLElement>()

  const saved = $derived(readSaved(host.data))
  const shown = $derived(shownIn(host.groups, host.selected, saved))
  const side = $derived(options.side === 'right' ? 'right' : 'left')
  const fit = (wanted: number) => listWidth(wanted, panelWidth!)
  const width = $derived(panelWidth === undefined ? null : (preview ?? fit(options.listWidth as number)))

  const sections = $derived.by(() => {
    const all = sectionsOf(host.groups)
    return all.map((section) => {
      const isFolded = all.length > 1 && saved.folded.includes(section.id)
      // 收合只是少列幾個，主畫面正在顯示的一定留著
      const rows = section.outputs.filter(({ id }) => !isFolded || shown.includes(id))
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

  function save(change: Partial<Saved>) {
    const next = writeSaved({ ...saved, ...change })
    if (JSON.stringify(next) !== JSON.stringify(writeSaved(saved))) host.save(next)
  }

  /** 只看這一個。 */
  function only(id: string) {
    save({ open: [] })
    host.select(id)
  }

  function toggle(id: string) {
    if (host.selected === null) return
    const next = toggled(shown, host.selected, id)
    save({ open: next.open })
    if (next.selected !== host.selected) host.select(next.selected)
  }

  const fold = (id: string) =>
    save({ folded: saved.folded.includes(id) ? saved.folded.filter((other) => other !== id) : [...saved.folded, id] })

  /** 換成只看上一個或下一個。 */
  function step(id: string, by: -1 | 1) {
    const next = rows[(rows.indexOf(id) + by + rows.length) % rows.length]
    list?.querySelector<HTMLElement>(`[data-name="${CSS.escape(next)}"]`)?.focus()
    only(next)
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

  export function act(key: string, id?: string) {
    if (id !== undefined && can(key, id)) toggle(id)
  }

  export function can(key: string, id?: string): boolean {
    if (id === undefined) return false
    return key === 'show' ? !shown.includes(id) : shown.includes(id) && shown.length > 1
  }
</script>

<div class={['layout', { reversed: side === 'right' }]} bind:clientWidth={panelWidth}>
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
              onselect={() => only(group.id)}
              onstep={(by) => step(group.id, by)}
              ontoggle={host.editing.active || (isShown && shown.length < 2) ? undefined : () => toggle(group.id)}
            />
          {/each}
        </div>
      {/each}
    </div>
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

<script lang="ts">
  import { tick } from 'svelte'
  import { fromAction } from 'svelte/attachments'
  import type { GroupState, ViewProps } from '../../../ui/layout-plugins/view.ts'
  import Grip from '../shared/Grip.svelte'
  import Level from '../shared/Level.svelte'
  import Main from '../shared/Main.svelte'
  import OutputIcon from '../shared/OutputIcon.svelte'
  import { sectionsOf } from '../shared/sections.ts'
  import { say, TEXTS } from '../shared/texts.ts'

  let { host, options }: ViewProps = $props()

  const sections = $derived(sectionsOf(host.groups))
  const ids = $derived(sections.flatMap(({ outputs }) => outputs.map(({ id }) => id)))
  const isMuted = ({ master }: GroupState) => master !== null && host.faders[master]?.muted === true
  /** 會影響分頁寬度的內容；音量改變時不需要重新量測。 */
  const widths = $derived(
    JSON.stringify([host.editing.active, host.groups.map((group) => [group.shortName, group.titleStyle, isMuted(group)])]),
  )

  /** 左右還有分頁的那一側淡出。 */
  function fade(bar: HTMLElement) {
    bar.toggleAttribute('data-more-left', bar.scrollLeft > 1)
    bar.toggleAttribute('data-more-right', bar.scrollLeft + bar.clientWidth < bar.scrollWidth - 1)
  }

  function watchFade(bar: HTMLElement) {
    void widths
    const observer = new ResizeObserver(() => fade(bar))
    observer.observe(bar)
    void tick().then(() => fade(bar))
    return () => observer.disconnect()
  }

  /** 選到的換了，或寬度改變時，把它捲進看得見的位置。 */
  function follow(bar: HTMLElement) {
    void host.selected
    const observer = new ResizeObserver(() =>
      bar.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' }),
    )
    observer.observe(bar)
    return () => observer.disconnect()
  }

  /** 上下滾動時左右捲動；要能取消，所以不能用 Svelte 預設的 passive 監聽。 */
  function wheel(bar: HTMLElement) {
    const onwheel = (event: WheelEvent) => {
      event.preventDefault()
      bar.scrollLeft += event.deltaY || event.deltaX
    }
    bar.addEventListener('wheel', onwheel, { passive: false })
    return () => bar.removeEventListener('wheel', onwheel)
  }

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLElement }) {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key]
    if (!step || event.altKey) return
    event.preventDefault()
    const tabs = [...event.currentTarget.closest('[role=tablist]')!.querySelectorAll<HTMLElement>('[role=tab]')]
    const next = (tabs.indexOf(event.currentTarget) + step + tabs.length) % tabs.length
    tabs[next].focus()
    host.select(ids[next])
  }
</script>

<div class="layout">
  {#if host.groups.length > 0}
    <div
      class="bar"
      role="tablist"
      data-tour="outputs"
      aria-label={say(TEXTS.chooseOutput, host.language)}
      onscroll={(event) => fade(event.currentTarget)}
      {@attach wheel}
      {@attach watchFade}
      {@attach follow}
    >
      {#each sections as section, index (section.id)}
        {#if index > 0}<span class="line"></span>{/if}
        <div class="section" role="presentation">
          {#each section.outputs as group (group.id)}
            {const { id, titleStyle, shortName } = $derived(group)}
            {const muted = $derived(isMuted(group))}
            <button
              type="button"
              role="tab"
              class={['tab', { offline: group.offline, hidden: group.hidden }]}
              aria-selected={id === host.selected}
              tabindex={id === host.selected ? 0 : -1}
              aria-label={muted ? `${group.name}, ${say(TEXTS.muted, host.language)}` : group.name}
              onclick={() => host.select(id)}
              {onkeydown}
              {@attach fromAction(host.parts.controls, () => ({ id, kind: 'output' as const }))}
            >
              <span class="heading">
                {#if titleStyle !== 'text'}<OutputIcon icon={group.icon} />{/if}
                {#if titleStyle !== 'icon'}<span class="name">{shortName}</span>{/if}
                {#if muted}<b>M</b>{/if}
                {#if host.editing.active && !group.hidden}<span class="grip"><Grip /></span>{/if}
              </span>
              <Level {host} id={group.master} />
            </button>
          {/each}
        </div>
      {/each}
    </div>
  {/if}
  <Main {host} {options} shown={host.selected === null ? [] : [host.selected]} />
</div>

<style>
  .layout {
    display: flex;
    flex: 1;
    flex-direction: column;
  }

  .bar {
    --fade-left: 0px;
    --fade-right: 0px;

    display: flex;
    flex: none;
    border-bottom: 1px solid var(--line);
    overflow-x: auto;
    scrollbar-width: none;
    mask-image: linear-gradient(
      90deg,
      transparent,
      #000 var(--fade-left),
      #000 calc(100% - var(--fade-right)),
      transparent
    );

    &:global([data-more-left]) {
      --fade-left: 28px;
    }

    &:global([data-more-right]) {
      --fade-right: 28px;
    }
  }

  /* 不影響排列，每個分頁一樣平分寬度；只用來分段，換順序時不會換到別段 */
  .section {
    display: contents;
  }

  .line {
    flex: none;
    margin: 0 8px;
    border-left: 1px dashed color-mix(in srgb, var(--text) 34%, transparent);
  }

  .tab {
    --icon-size: 17px;

    position: relative;
    isolation: isolate;
    flex: 1 0 104px;
    min-height: 0;
    padding: 8px 12px 9px;
    border: 0;
    border-radius: 0;
    background: none;
    color: var(--dim);
    text-align: center;
    scroll-margin: 30px;

    &:focus-visible {
      outline-offset: -2px;
    }

    &[aria-selected='true'] {
      background: var(--panel);
      box-shadow: inset 0 2px var(--live);
      color: var(--text);
    }

    &:global([data-overload]) {
      background-color: rgb(255 93 119 / 0.15);
      box-shadow: inset 0 2px var(--hot);
      color: #ff8a9d;
    }

    &:global([data-dragging]) {
      outline: 2px dashed var(--live);
      outline-offset: -2px;
      opacity: 0.55;
      cursor: grabbing;
    }

    &.offline {
      opacity: 0.55;
    }

    &.hidden {
      opacity: 0.5;

      &:is(:hover, :focus-visible) {
        opacity: 0.85;
      }
    }

    :global(.level) {
      margin-top: 3px;
    }
  }

  .heading {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    max-width: 176px;
    min-height: 21px;
    margin-inline: auto;
    padding: 0 12px;
  }

  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    flex: none;
    padding: 0 4px;
    border-radius: 4px;
    background: var(--hot);
    color: #23040a;
    font: 700 11px/15px sans-serif;
  }

  .grip {
    position: absolute;
    top: 4px;
    right: 0;
  }

  @container panel (max-width: 500px) {
    .tab {
      flex-basis: 88px;
      padding-inline: 6px;
    }

    .heading {
      padding: 0 10px;
    }
  }
</style>

<script lang="ts">
  import type { GroupView, OutputEvents, OutputShape } from '../state/view.ts'
  import { t } from '../i18n/index.svelte.ts'
  import { useMeters } from './context.ts'
  import { arrowStep } from './edit/drag.ts'
  import { channelIds, outputTitle } from './output.ts'
  import AiMark from './AiMark.svelte'
  import OutputLabel from './OutputLabel.svelte'

  interface Props {
    group: GroupView
    shape: Exclude<OutputShape, 'current'>
    selected: boolean
    events: OutputEvents
  }

  let { group, shape, selected, events }: Props = $props()

  const board = useMeters()
  const title = $derived(outputTitle(group))
  const movable = $derived(events.edit !== undefined && !group.hidden)

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLElement }) {
    const move = event.altKey && arrowStep(event)
    if (move && movable) {
      event.preventDefault()
      events.edit!.nudge(group.id, move, event.currentTarget)
      return
    }
    const [back, forward] = shape === 'tab' ? ['ArrowLeft', 'ArrowRight'] : ['ArrowUp', 'ArrowDown']
    const step = { [back]: -1, [forward]: 1 }[event.key]
    if (!step || event.altKey) return
    event.preventDefault()
    const items = [...event.currentTarget.closest('[role=tablist]')!.querySelectorAll<HTMLElement>('[role=tab]')]
    const next = items[(items.indexOf(event.currentTarget) + step + items.length) % items.length]
    next.focus()
    // 展開的清單選了就會收起，所以先只移動焦點，按 Enter 才切換
    if (shape !== 'option') events.select(next.dataset.output!)
  }

  function oncontextmenu(event: MouseEvent & { currentTarget: HTMLElement }) {
    event.preventDefault()
    const box = event.currentTarget.getBoundingClientRect()
    // 用鍵盤開啟時沒有滑鼠位置
    events.menu(group.id, event.clientX || box.left + 20, event.clientY || box.bottom)
  }
</script>

<button
  type="button"
  role="tab"
  class={[
    shape,
    {
      offline: !group.online || group.absent,
      hidden: group.hidden,
      movable,
      dragging: events.edit?.dragging === group.id,
    },
  ]}
  data-output={group.id}
  aria-selected={selected}
  tabindex={selected ? 0 : -1}
  title={movable ? `${title} · ${t('moveOutput')}` : title}
  aria-label={title}
  onclick={() => events.select(group.id)}
  onpointerdown={(event) => movable && events.edit!.grab(group.id, event)}
  {onkeydown}
  {oncontextmenu}
  {@attach (element) => board.overload(() => channelIds(group), element)}
  {@attach (element) => events.move.target(element, () => group.id)}
>
  {#if group.aiMark && !selected}<AiMark mark={group.aiMark} label={false} />{/if}
  <OutputLabel {group} {shape} {movable} />
</button>

<style>
  button {
    position: relative;
    isolation: isolate;
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 38px;
    padding: 4px 9px 5px;
    border: 0;
    border-radius: 7px;
    background: none;
    color: var(--dim);
    text-align: left;
    scroll-margin: 30px;

    &:focus-visible {
      outline-offset: -2px;
    }

    &:hover {
      background: rgb(255 255 255 / 0.05);
      color: var(--text);
    }

    &[aria-selected='true'] {
      background: var(--raise);
      box-shadow: inset 3px 0 var(--mark, var(--live));
      color: var(--text);
    }

    &:global([data-overload]) {
      --mark: var(--hot);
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

    &.movable {
      touch-action: none;
    }

    &.dragging {
      outline: 2px dashed var(--live);
      outline-offset: -2px;
      opacity: 0.55;
      cursor: grabbing;
    }
  }

  .option {
    min-height: 36px;
  }

  .rail {
    min-height: 46px;
    padding: 4px 3px 5px;
    text-align: center;
  }

  .tab {
    flex: 1 0 104px;
    width: auto;
    min-height: 0;
    padding: 8px 12px 9px;
    border-radius: 0;
    text-align: center;

    &:hover {
      background: none;
      color: var(--dim);
    }

    &[aria-selected='true'] {
      background: var(--panel);
      box-shadow: inset 0 2px var(--live);
      color: var(--text);
    }

    &:global([data-overload]) {
      box-shadow: inset 0 2px var(--hot);
    }
  }

  @container panel (max-width: 500px) {
    .tab {
      flex-basis: 88px;
      padding-inline: 6px;
    }
  }
</style>

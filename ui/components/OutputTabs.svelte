<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { GroupView } from '../state/view.ts'
  import AiMark from './AiMark.svelte'
  import { useMeters } from './context.ts'
  import Meter from './Meter.svelte'

  interface Props {
    groups: GroupView[]
    selected: string
    showEngineInfo: boolean
    onselect: (id: string) => void
    onmenu: (channelId: string, x: number, y: number) => void
  }

  let { groups, selected, showEngineInfo, onselect, onmenu }: Props = $props()

  const board = useMeters()

  function onkeydown(event: KeyboardEvent, index: number) {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key]
    if (!step || event.altKey) return
    event.preventDefault()
    const next = (index + step + groups.length) % groups.length
    onselect(groups[next].id)
    const tabs = (event.currentTarget as HTMLElement).parentElement!
    ;(tabs.children[next] as HTMLElement).focus()
  }

  function oncontextmenu(event: MouseEvent & { currentTarget: HTMLElement }, group: GroupView) {
    event.preventDefault()
    const box = event.currentTarget.getBoundingClientRect()
    onmenu(group.id, event.clientX || box.left + 20, event.clientY || box.bottom)
  }
</script>

<div class="tabs" role="tablist">
  {#each groups as group, index (group.id)}
    <button
      type="button"
      role="tab"
      class={{ offline: !group.online || group.absent }}
      aria-selected={group.id === selected}
      tabindex={group.id === selected ? 0 : -1}
      title={group.absent ? `${group.name} · ${t('removed')}` : group.name}
      onclick={() => onselect(group.id)}
      onkeydown={(event) => onkeydown(event, index)}
      oncontextmenu={(event) => oncontextmenu(event, group)}
      {@attach (element) => board.overload(() => group.channels.map((channel) => channel.id), element)}
    >
      {#if group.aiMark && group.id !== selected}<AiMark mark={group.aiMark} label={false} />{/if}
      <span class="name">{group.name}</span>
      {#if showEngineInfo && group.engineInfo}<small>{group.engineInfo}</small>{/if}
      <!-- 沒有總輸出時保留位置，各分頁的名稱才會對齊 -->
      <span class="meter">
        {#if group.hasMaster}<Meter id={group.id} scale="linear" split={false} horizontal />{/if}
      </span>
    </button>
  {/each}
</div>

<style>
  .tabs {
    display: flex;
    flex: none;
    border-bottom: 1px solid var(--line);
    overflow-x: auto;
    scrollbar-width: none;
  }

  button {
    position: relative;
    isolation: isolate;
    flex: 1 0 104px;
    padding: 8px 12px 9px;
    border: 0;
    border-radius: 0;
    background: none;
    color: var(--dim);
    text-align: center;
    white-space: nowrap;

    &:focus-visible {
      outline-offset: -2px;
    }

    &[aria-selected='true'] {
      background: var(--panel);
      box-shadow: inset 0 2px var(--live);
      color: var(--text);
    }

    &.offline {
      opacity: 0.55;
    }

    &:global([data-overload]) {
      background-color: rgb(255 93 119 / 0.15);
      box-shadow: inset 0 2px var(--hot);
      color: #ff8a9d;
    }
  }

  :global([data-effects='full']) button {
    transition:
      background-color 0.7s ease-in-out,
      color 0.7s ease-in-out,
      box-shadow 0.7s ease-in-out;

    &:global([data-overload]) {
      transition-duration: 0.4s;
    }
  }

  .name {
    display: block;
    padding: 0 12px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  small {
    display: block;
    color: var(--dim);
    font-size: 11px;
    line-height: 14px;
  }

  .meter {
    display: block;
    height: 4px;
    margin-top: 3px;
    border-radius: 2px;
  }

  @container panel (max-width: 500px) {
    button {
      flex-basis: 88px;
      padding-inline: 6px;
    }

    .name {
      padding: 0 10px;
    }
  }
</style>

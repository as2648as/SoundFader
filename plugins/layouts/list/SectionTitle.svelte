<!-- 一段的標題：按下收合或展開；收起來的輸出過載時也看得到 -->
<script lang="ts">
  import type { GroupState, Host } from '../../../ui/layout-plugins/view.ts'
  import { say, TEXTS } from '../shared/texts.ts'

  interface Props {
    host: Host
    name: string
    /** 收起來的輸出。 */
    concealed: readonly GroupState[]
    isFolded: boolean
    ontoggle: () => void
  }

  let { host, name, concealed, isFolded, ontoggle }: Props = $props()

  const overload = $derived(concealed.some(({ master }) => master !== null && host.faders[master]?.overload))
  const action = $derived(say(isFolded ? TEXTS.unfold : TEXTS.fold, host.language))
  const notes = $derived([
    ...(concealed.length > 0 ? [say(TEXTS.foldedCount, host.language, { count: concealed.length })] : []),
    ...(overload ? [say(TEXTS.overload, host.language)] : []),
  ])
</script>

<button
  type="button"
  class={{ overload }}
  aria-expanded={!isFolded}
  title={action}
  aria-label="{name}：{action}{notes.length > 0 ? ` (${notes.join(', ')})` : ''}"
  onclick={ontoggle}
>
  <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M4 2.5 8 6l-4 3.5" /></svg>
  <span>{name}</span>
  {#if concealed.length > 0}<b>{overload ? '! ' : ''}{concealed.length}</b>{/if}
</button>

<style>
  button {
    display: flex;
    align-items: center;
    gap: 5px;
    width: 100%;
    min-height: 0;
    padding: 0 8px 4px 6px;
    border: 0;
    border-radius: 5px;
    background: none;
    color: var(--dim);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.02em;
    text-align: left;

    &:first-child {
      padding-top: 2px;
    }

    &:hover {
      color: var(--text);
    }

    &:focus-visible {
      outline-offset: -2px;
    }

    &.overload {
      color: var(--hot);
    }
  }

  svg {
    flex: none;
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;

    [aria-expanded='true'] > & {
      rotate: 90deg;
    }
  }

  span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    margin-left: auto;
    font-weight: 600;
  }

  @container list (max-width: 97px) {
    button {
      justify-content: center;
      gap: 2px;
      padding-inline: 0;
      font-size: 10px;
    }

    b {
      margin: 0;
    }
  }
</style>

<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { ChannelEditing, ChannelView } from '../../state/view.ts'
  import { arrowStep } from './fader-drag.svelte.ts'

  interface Props {
    channel: ChannelView
    edit: ChannelEditing
    /** 橫向推桿放在名稱前面，直向疊在上緣。 */
    horizontal?: boolean
  }

  let { channel, edit, horizontal = false }: Props = $props()

  const DOTS = [3, 9, 15]

  const label = $derived(channel.hidden ? t('showAgain') : channel.locked ? t('locked') : t('moveFader'))
  const movable = $derived(!channel.hidden && !channel.locked)

  function onkeydown(event: KeyboardEvent) {
    const step = arrowStep(event)
    if (!step || !movable) return
    event.preventDefault()
    edit.nudge(channel.id, step)
  }
</script>

<button
  type="button"
  class={['grip', { horizontal, hidden: channel.hidden, movable }]}
  title={label}
  aria-label="{channel.title}: {label}"
  data-grip
  disabled={channel.locked && !channel.hidden}
  onclick={() => channel.hidden && edit.show(channel.id)}
  onpointerdown={(event) => movable && edit.grab(channel.id, event)}
  {onkeydown}
>
  {#if channel.hidden}
    <svg class="eye" width="15" height="13" viewBox="0 0 16 14" aria-hidden="true">
      <path d="M1.5 7S4 2.8 8 2.8 14.5 7 14.5 7 12 11.2 8 11.2 1.5 7 1.5 7Z" />
      <circle cx="8" cy="7" r="1.8" />
      <path d="m2.5 12.5 11-11" />
    </svg>
  {:else if channel.locked}
    <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
      <path
        d="M3 5V3.6a3 3 0 0 1 6 0V5h.5c.3 0 .5.2.5.5v5c0 .3-.2.5-.5.5h-7a.5.5 0 0 1-.5-.5v-5c0-.3.2-.5.5-.5H3Zm1.3 0h3.4V3.6a1.7 1.7 0 0 0-3.4 0V5Z"
      />
    </svg>
  {:else if horizontal}
    <svg width="10" height="18" viewBox="0 0 10 18" aria-hidden="true">
      {#each DOTS as at (at)}<circle cx="2" cy={at} r="1.5" /><circle cx="8" cy={at} r="1.5" />{/each}
    </svg>
  {:else}
    <svg width="18" height="10" viewBox="0 0 18 10" aria-hidden="true">
      {#each DOTS as at (at)}<circle cx={at} cy="2" r="1.5" /><circle cx={at} cy="8" r="1.5" />{/each}
    </svg>
  {/if}
</button>

<style>
  .grip {
    position: absolute;
    inset: 0 0 auto;
    z-index: 1;
    display: grid;
    place-items: center;
    width: 100%;
    height: 16px;
    min-height: 0;
    padding: 0;
    border: 0;
    background: none;
    color: var(--dim);
    opacity: 0.65;

    &:is(:hover, :focus-visible) {
      opacity: 1;
    }

    &:disabled {
      opacity: 0.45;
      cursor: default;
    }
  }

  .movable {
    cursor: grab;
    touch-action: none;

    &:active {
      cursor: grabbing;
    }
  }

  .horizontal {
    position: static;
    flex: none;
    width: 14px;
    height: 34px;
  }

  .hidden {
    color: var(--text);
    opacity: 1;
  }

  .eye {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
  }
</style>

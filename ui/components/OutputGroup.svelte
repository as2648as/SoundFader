<script lang="ts">
  import type { Direction } from '../state/api.ts'
  import type { ChannelEvents, Effects, FaderLook, GroupView } from '../state/view.ts'
  import ChannelRow from './ChannelRow.svelte'
  import ChannelStrip from './ChannelStrip.svelte'

  interface Props {
    group: GroupView
    look: FaderLook
    effects: Effects
    events: ChannelEvents
    direction: Direction
    /** 單一輸出的尺寸較大，總覽放在卡片內。 */
    compact: boolean
  }

  let { group, look, effects, events, direction, compact }: Props = $props()

  const twoLines = $derived(group.channels.some((channel) => channel.titleStyle === 'both'))
</script>

<div
  class={['group', direction, 'scroll', { compact, offline: !group.online || group.absent }]}
  data-rows={direction === 'horizontal' ? '' : undefined}
  data-two-lines={direction === 'vertical' && twoLines ? '' : undefined}
>
  {#each group.channels as channel (channel.id)}
    {#if direction === 'vertical'}
      <ChannelStrip {channel} {look} {effects} {events} {compact} />
    {:else}
      <ChannelRow {channel} {look} {effects} {events} {compact} />
    {/if}
  {/each}
</div>

<style>
  .offline > :global(*) {
    opacity: 0.45;
  }

  .vertical {
    display: flex;
    justify-content: safe var(--align, center);
    gap: 8px;
    padding: 3px 3px 8px;
    overflow-x: auto;

    &.compact {
      gap: 6px;
      padding: 2px 0 4px;
    }
  }

  .horizontal:not(.compact) {
    padding: 3px;
  }

  @container content (max-width: 500px) {
    .vertical:not(.compact) {
      gap: 4px;
      padding-inline: 0;
    }
  }

  @container card (max-width: 430px) {
    .vertical.compact {
      gap: 4px;
    }
  }
</style>

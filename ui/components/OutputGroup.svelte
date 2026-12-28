<script lang="ts">
  import type { Direction } from '../state/api.ts'
  import type { ChannelEvents, ChannelView, Effects, FaderLook, GroupView } from '../state/view.ts'
  import ChannelRow from './ChannelRow.svelte'
  import ChannelStrip from './ChannelStrip.svelte'

  interface Props {
    group: GroupView
    /** 要顯示的推桿；沒有指定時是全部。 */
    channels?: ChannelView[]
    look: FaderLook
    effects: Effects
    events: ChannelEvents
    direction: Direction
    /** 單一輸出的尺寸較大，總覽放在卡片內。 */
    compact: boolean
    /** 總覽折疊後只剩總輸出的群組。 */
    folded?: boolean
  }

  let { group, channels = group.channels, look, effects, events, direction, compact, folded = false }: Props = $props()

  // 看不到的推桿被 AI 改過時，標示在總推桿上；沒有總推桿時標示在第一支
  const mark = $derived(
    folded ? group.aiMark : group.channels.find((channel) => channel.aiMark && !channels.includes(channel))?.aiMark,
  )
  const holder = $derived(channels.find(({ isMaster }) => isMaster) ?? channels[0])
  const marked = $derived(
    mark ? channels.map((channel) => (channel === holder ? { ...channel, aiMark: channel.aiMark ?? mark } : channel)) : channels,
  )
  const twoLines = $derived(channels.some((channel) => channel.titleStyle === 'both'))
</script>

<div
  class={['group', direction, 'scroll', { compact, folded, offline: !group.online || group.absent }]}
  data-rows={direction === 'horizontal' && !folded ? '' : undefined}
  data-two-lines={direction === 'vertical' && twoLines ? '' : undefined}
>
  {#each marked as channel (channel.id)}
    {#if direction === 'vertical'}
      <ChannelStrip {channel} {look} {effects} {events} {compact} {folded} />
    {:else}
      <ChannelRow {channel} {look} {effects} {events} {compact} {folded} />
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

  .vertical.folded {
    justify-content: center;
  }

  .horizontal:not(.compact) {
    padding: 3px;
  }

  @container panel (height < 520px) {
    .vertical:not(.compact) {
      padding-block: 2px 4px;
    }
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

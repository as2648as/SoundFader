<script lang="ts">
  import type { Direction } from '../state/api.ts'
  import type { ChannelEvents, ChannelView, FaderLook, GroupView } from '../state/view.ts'
  import type { Place } from '../style-plugins/api.ts'
  import Slot from './fader/Slot.svelte'

  interface Props {
    group: GroupView
    /** 要顯示的推桿；沒有指定時是全部。 */
    channels?: ChannelView[]
    look: FaderLook
    events: ChannelEvents
    direction: Direction
    /** 單一輸出的空間較大；折疊後只剩總輸出的群組不列出名稱。 */
    place: Place
    /** 使用者固定的推桿高度。 */
    fixed?: number | null
    /** 使用者固定的直向推桿寬度。 */
    width?: number | null
  }

  let { group, channels = group.channels, look, events, direction, place, fixed = null, width = null }: Props = $props()

  const folded = $derived(place === 'folded' || place === 'line')
  // 看不到的推桿被 AI 改過時，標示在總推桿上；沒有總推桿時標示在第一支
  const mark = $derived(
    folded ? group.aiMark : group.channels.find((channel) => channel.aiMark && !channels.includes(channel))?.aiMark,
  )
  const holder = $derived(channels.find(({ isMaster }) => isMaster) ?? channels[0])
  const marked = $derived(
    mark ? channels.map((channel) => (channel === holder ? { ...channel, aiMark: channel.aiMark ?? mark } : channel)) : channels,
  )
  const twoLines = $derived(direction === 'vertical' && channels.some((channel) => channel.titleStyle === 'both'))
</script>

<div
  class={['group', direction, 'scroll', { compact: place !== 'single', folded, offline: !group.online || group.absent }]}
>
  {#each marked as channel (channel.id)}
    <Slot {channel} {look} {events} horizontal={direction === 'horizontal'} {place} {fixed} {width} {twoLines} />
  {/each}
</div>

<style>
  .offline > :global(*) {
    opacity: 0.45;
  }

  /* --edges 是直條左右的框線與內距；太窄時只有扣掉它的部分等比例縮小，操作區才不會有寬有窄 */
  .vertical {
    --edges: 18px;

    display: flex;
    justify-content: safe var(--align, center);
    gap: 8px;
    padding: 3px 3px 8px;
    overflow-x: auto;

    &.compact {
      --edges: 10px;

      gap: 6px;
      padding: 2px 0 4px;
    }
  }

  /* 推桿的高度全部固定時沒有可以填滿的，整排在空間裡上下置中；混用時由會拉長的填滿，固定的靠下 */
  .vertical:not(:has(> :global(:not(.rigid)))) {
    max-height: max-content;
    margin-block: auto;
  }

  .vertical.folded {
    justify-content: center;
  }

  .horizontal:not(.compact) {
    padding: 3px;

    > :global(*) {
      margin-bottom: 6px;
    }
  }

  @container panel (height < 520px) {
    .vertical:not(.compact) {
      padding-block: 2px 4px;
    }
  }

  @container content (max-width: 500px) {
    .vertical:not(.compact) {
      --edges: 8px;

      gap: 4px;
      padding-inline: 0;
    }
  }

  @container card (max-width: 430px) {
    .vertical.compact {
      --edges: 6px;

      gap: 4px;
    }
  }
</style>

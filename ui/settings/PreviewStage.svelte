<!-- 預覽裡的推桿：一支推桿與它的總輸出，直向、橫向，以及清單用的精簡形式 -->
<script lang="ts">
  import { provideMeters } from '../components/context.ts'
  import Icon from '../components/base/Icon.svelte'
  import Slot from '../components/fader/Slot.svelte'
  import { titleColumnWidth } from '../layout/titles.ts'
  import type { MeterBoard } from '../state/meters.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { ChannelEvents, ChannelView } from '../state/view.ts'

  interface Props {
    /** 建立後不會更換。 */
    board: MeterBoard
    channels: [fader: ChannelView, master: ChannelView]
    panel: Panel
    /** 也畫出精簡形式；只有精簡的樣式不畫其他形式。 */
    compact: boolean
  }

  let { board, channels, panel, compact }: Props = $props()

  // svelte-ignore state_referenced_locally
  provideMeters(board)

  const [fader, master] = $derived(channels)
  const isFull = $derived(!compact || fader.style.full !== undefined)
  const twoLines = $derived(channels.some(({ titleStyle }) => titleStyle === 'both'))

  /** 名稱欄和總覽一樣依最長的名稱決定。 */
  function fitNames(row: HTMLElement) {
    void channels
    const icon = row.querySelector('[data-title-icon]')
    const textWidth = row.querySelector('[data-title-text]')?.scrollWidth ?? 0
    row.style.setProperty('--title-column', `${titleColumnWidth([{ hasIcon: !!icon?.getBoundingClientRect().width, textWidth }], false)}px`)
  }

  const ignore = () => {}
  const events: ChannelEvents = $derived({
    hold: ignore,
    level: ignore,
    mute: ignore,
    solo: ignore,
    menu: ignore,
    styles: panel.styleEvents,
  })
</script>

<div class="stage" inert>
  {#if isFull}
    <div class="strips">
      {#each channels as channel (channel.id)}
        <Slot {channel} look={panel.settings} {events} horizontal={false} place="group" {twoLines} />
      {/each}
    </div>
    <div class="row" {@attach fitNames}>
      <Slot channel={fader} look={panel.settings} {events} horizontal place="group" />
    </div>
  {/if}
  {#if compact}
    <div class="line">
      <Icon icon={master.icon} />
      <span>{master.title}</span>
      <Slot channel={master} look={panel.settings} {events} horizontal place="compact" />
    </div>
  {/if}
</div>

<style>
  .stage {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 16px;
  }

  .strips {
    --fader-flex: none;
    --fader-height: 150px;

    display: flex;
    flex: none;
    gap: 6px;
    max-width: 100%;

    /* 外框照內容決定寬度，所以每一支要先有自己的寬度 */
    > :global(*) {
      width: var(--natural-width);
    }
  }

  .row {
    flex: 1 1 220px;
    min-width: 0;
  }

  .line {
    --icon-size: 18px;

    display: flex;
    flex: 0 1 190px;
    align-items: center;
    gap: 8px;
    min-width: 0;

    > span {
      flex: 1;
      min-width: 0;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }
</style>

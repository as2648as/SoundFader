<script lang="ts">
  import { provideMeters } from '../components/context.ts'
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
    /** 窄視窗只有橫向推桿，過載要看總輸出那一列。 */
    showMasterRow: boolean
  }

  let { board, channels, panel, showMasterRow }: Props = $props()

  // svelte-ignore state_referenced_locally
  provideMeters(board)

  /** 名稱欄和總覽一樣依最長的名稱決定。 */
  function fitNames(rows: HTMLElement) {
    void channels
    const titles = [...rows.querySelectorAll('[data-row]')].map((row) => ({
      hasIcon: !!row.querySelector('[data-title-icon]')?.getBoundingClientRect().width,
      textWidth: row.querySelector('[data-title-text]')?.scrollWidth ?? 0,
    }))
    rows.style.setProperty('--title-column', `${titleColumnWidth(titles, false)}px`)
  }

  const ignore = () => {}
  /** 預覽不接受操作，不會影響實際音量。 */
  const events: ChannelEvents = $derived({
    hold: ignore,
    level: ignore,
    mute: ignore,
    solo: ignore,
    menu: ignore,
    styleFailed: panel.styleFailed,
    styleShown: panel.styleShown,
  })
  const twoLines = $derived(channels.some(({ titleStyle }) => titleStyle === 'both'))
</script>

<div class="card" inert>
  <div class="strips">
    {#each channels as channel (channel.id)}
      <Slot {channel} look={panel.settings} {events} horizontal={false} place="group" {twoLines} />
    {/each}
  </div>
  <div class="rows" {@attach fitNames}>
    <Slot channel={channels[0]} look={panel.settings} {events} horizontal place="group" />
    {#if showMasterRow}
      <div class="master">
        <Slot channel={channels[1]} look={panel.settings} {events} horizontal place="group" />
      </div>
    {/if}
  </div>
</div>

<style>
  .card {
    container: card / inline-size;
    min-width: 0;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--panel);
  }

  .strips {
    --fader-flex: none;
    --fader-height: 150px;

    display: flex;
    justify-content: center;
    gap: 6px;
    padding: 2px 0 4px;
  }

  .rows {
    margin-top: 4px;
    padding-top: 4px;
    border-top: 1px solid var(--line);
  }

  .master {
    display: none;
  }

  @container card (max-width: 430px) {
    .strips {
      gap: 4px;
    }
  }

  @container pane (max-width: 440px) {
    .card {
      padding: 2px 8px;
    }

    .strips {
      display: none;
    }

    .rows {
      margin: 0;
      padding: 0;
      border: 0;
    }

    .master {
      display: block;
    }
  }
</style>

<script lang="ts">
  import ChannelRow from '../components/ChannelRow.svelte'
  import ChannelStrip from '../components/ChannelStrip.svelte'
  import { provideMeters } from '../components/context.ts'
  import type { Settings } from '../state/api.ts'
  import type { MeterBoard } from '../state/meters.ts'
  import type { ChannelEvents, ChannelView } from '../state/view.ts'

  interface Props {
    /** 建立後不會更換。 */
    board: MeterBoard
    channels: [fader: ChannelView, master: ChannelView]
    settings: Settings
    /** 窄視窗只有橫向推桿，過載要看總輸出那一列。 */
    showMasterRow: boolean
  }

  let { board, channels, settings, showMasterRow }: Props = $props()

  // svelte-ignore state_referenced_locally
  provideMeters(board)

  const ignore = () => {}
  /** 預覽不接受操作，不會影響實際音量。 */
  const events: ChannelEvents = { hold: ignore, level: ignore, mute: ignore, solo: ignore, menu: ignore }
</script>

<div class="card" inert>
  <div class="strips">
    {#each channels as channel (channel.id)}
      <ChannelStrip {channel} look={settings} effects={settings.effects} {events} compact />
    {/each}
  </div>
  <div class="rows">
    <ChannelRow channel={channels[0]} look={settings} effects={settings.effects} {events} compact />
    {#if showMasterRow}
      <div class="master">
        <ChannelRow channel={channels[1]} look={settings} effects={settings.effects} {events} compact />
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
    --fader-height: 230px;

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

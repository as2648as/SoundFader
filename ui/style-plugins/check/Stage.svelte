<!-- 合格測試的舞台：同時畫出好幾種情況，外層和主畫面相同的部分只有容器與 CSS 變數 -->
<script lang="ts">
  import { provideMeters } from '../../components/context.ts'
  import Slot from '../../components/fader/Slot.svelte'
  import type { MeterBoard } from '../../state/meters.ts'
  import type { ChannelEvents } from '../../state/view.ts'
  import type { Scene } from './page.ts'

  interface Props {
    board: MeterBoard
    stage: { scenes: Scene[] }
    onfail: (name: string, reason: unknown) => void
  }

  let { board, stage, onfail }: Props = $props()

  // svelte-ignore state_referenced_locally
  provideMeters(board)

  const ignore = () => {}
  const events: ChannelEvents = { hold: ignore, level: ignore, mute: ignore, solo: ignore, menu: ignore }
  const look = { soloButton: true, step: 1, fineStep: 0.5 }
</script>

<div class="stage">
  {#each stage.scenes as { name, style, options, channel, horizontal, place, width, height } (name)}
    <!-- 橫向的一列不夠高時會自己變高，直向由主程式決定高度 -->
    <div
      class={['content', { horizontal, group: place !== 'single' }]}
      style:width="{width}px"
      style:min-height="{height}px"
      style:height={horizontal ? undefined : `${height}px`}
      data-scene={name}
    >
      <div class="card">
        <Slot {channel} {style} {options} {look} {events} {horizontal} {place} onfail={(_, reason) => onfail(name, reason)} onshown={ignore} />
      </div>
    </div>
  {/each}
</div>

<style>
  .stage {
    container: panel / size;
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-content: flex-start;
    gap: 10px;
    width: 1600px;
    height: 100%;
    overflow: auto;
  }

  .content {
    --title-column: 70px;

    container: content / inline-size;
    flex: none;
  }

  .card {
    display: flex;
    height: 100%;
    min-height: inherit;
  }

  .group {
    --fader-flex: 1 1 150px;
    --fader-min: 56px;

    > .card {
      container: card / inline-size;
    }
  }

  .horizontal > .card {
    flex-direction: column;
  }
</style>

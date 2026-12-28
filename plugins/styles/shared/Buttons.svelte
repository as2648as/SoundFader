<!-- 靜音與獨奏。CSS 變數：--buttons-gap 間距，--buttons-height 高度 -->
<script lang="ts">
  import type { FaderStyleProps } from '../../../ui/style-plugins/api.ts'
  import { breathe } from '../../../ui/style-plugins/kit/effects.ts'

  let { channel, controls, meter, options }: FaderStyleProps = $props()

  const breathes = $derived(channel.muted && options.effects === 'full')
</script>

<div class="buttons">
  {#if channel.hasMute}
    <button type="button" class={['mute', { on: channel.muted }]} {@attach controls.mute} {@attach breathes && breathe(meter)}>M</button>
  {/if}
  {#if channel.hasSolo}
    <button type="button" class={['solo', { on: channel.soloed }]} {@attach controls.solo}>S</button>
  {/if}
</div>

<style>
  .buttons {
    display: flex;
    gap: var(--buttons-gap, 6px);
    width: 100%;
  }

  button {
    flex: 1;
    min-width: 0;
    min-height: var(--buttons-height, 30px);
    padding: 0;
  }

  /* 整組鎖定時已經變淡，按鈕不再另外變淡 */
  button:disabled {
    opacity: 1;
  }

  .mute.on {
    border-color: var(--hot);
    background: var(--hot);
    color: #23040a;
    font-weight: 700;
  }

  .solo.on {
    border-color: var(--solo);
    background: var(--solo);
    color: #241a02;
    font-weight: 700;
  }

  @container strip (max-width: 62px) {
    .buttons {
      gap: 3px;
    }

    button {
      font-size: 12px;
    }
  }
</style>

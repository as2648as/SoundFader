<script lang="ts">
  import type { FaderStyleProps } from '../../../ui/style-plugins/api.ts'
  import Title from '../../../ui/style-plugins/kit/Title.svelte'

  let { channel, controls, meter, options }: FaderStyleProps = $props()

  const folded = $derived(channel.horizontal && (channel.place === 'folded' || channel.place === 'line'))
  const level = $derived.by(() => {
    if (options.breaks && channel.muted) throw new Error('故障')
    return channel.level
  })
</script>

<div class={['neon', { horizontal: channel.horizontal, overload: channel.overload }]}>
  {#if !folded}<Title {channel} {controls} />{/if}
  <span class="level" {@attach controls.level}>{level}</span>
  <div class="fader" {@attach controls.fader}><i {@attach meter.cover}></i></div>
  {#if channel.hasMute}<button type="button" class={{ on: channel.muted }} {@attach controls.mute}>M</button>{/if}
  {#if channel.hasSolo}<button type="button" class={{ on: channel.soloed }} {@attach controls.solo}>S</button>{/if}
</div>

<style>
  .neon {
    display: flex;
    flex-direction: column;
    gap: 4px;
    border: 1px solid rgb(1 2 3);

    &.horizontal {
      flex-direction: row;
      align-items: center;
    }

    &.overload {
      color: var(--hot);
    }
  }

  .level {
    flex: none;
    width: 56px;
  }

  .fader {
    position: relative;
    flex: 1;
    min-width: 40px;
    min-height: 30px;
    background: #345;
  }

  i {
    position: absolute;
    inset: 0;
    background: #111;
  }

  button {
    flex: none;
    min-width: 26px;
    min-height: 26px;
    padding: 0;
  }

  .on {
    background: var(--hot);
  }
</style>

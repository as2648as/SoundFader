<!-- 備用樣式的外觀：沒有插件可以用，或插件的樣式不合格時使用。只求看得清楚、能操作 -->
<script lang="ts">
  import type { FaderStyleProps } from '../../style-plugins/api.ts'
  import Meter from '../../style-plugins/kit/Meter.svelte'
  import Title from '../../style-plugins/kit/Title.svelte'

  let { channel, controls, meter }: FaderStyleProps = $props()

  const isTitled = $derived(!channel.horizontal || channel.place === 'single' || channel.place === 'group')
</script>

<div class={['strip', { row: channel.horizontal, overload: channel.overload, absent: channel.absent, silent: channel.silent }]}>
  {#if isTitled}<div class="title"><Title {channel} {controls} /></div>{/if}
  <span class="level" {@attach controls.level}>{channel.level}</span>
  <div class="well" style:--position={channel.position} {@attach controls.fader}>
    <span class="track">
      <span class="meter"><Meter {channel} {meter} /></span>
      <span class="cap"></span>
    </span>
  </div>
  <div class="buttons">
    {#if channel.hasMute}<button class={{ on: channel.muted }} {@attach controls.mute}>M</button>{/if}
    {#if channel.hasSolo}<button class={['solo', { on: channel.soloed }]} {@attach controls.solo}>S</button>{/if}
  </div>
</div>

<style>
  .strip {
    --title-shrink: 0;

    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 12px 4px 8px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--panel);
  }

  .overload {
    border-color: var(--hot);

    .level {
      color: var(--hot);
    }
  }

  .absent {
    border-style: dashed;
  }

  .title {
    width: 100%;
    min-width: 0;
  }

  .level {
    width: 100%;
    font-size: 14px;
    text-align: center;
  }

  .well {
    flex: var(--fader-flex, 1 1 100px);
    width: 100%;
    max-width: 44px;
    height: var(--fader-height, auto);
    min-height: var(--fader-min, 100px);
    padding: 12px 0;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--well);
  }

  .track {
    position: relative;
    display: block;
    height: 100%;
  }

  .meter {
    position: absolute;
    inset: 0 calc(50% - 5px);
  }

  .cap {
    position: absolute;
    inset-inline: 3px;
    top: calc((1 - var(--position)) * 100%);
    height: 6px;
    border-radius: 2px;
    background: var(--channel);
    translate: 0 -50%;
  }

  .silent :is(.level, .well) {
    opacity: 0.45;
  }

  .buttons {
    display: flex;
    gap: 3px;
    width: 100%;
  }

  button {
    flex: 1;
    min-width: 0;
    min-height: 26px;
    padding: 0;

    &:disabled {
      opacity: 1;
    }
  }

  .on {
    border-color: var(--hot);
    background: var(--hot);
    color: #23040a;
    font-weight: 700;

    &.solo {
      border-color: var(--solo);
      background: var(--solo);
      color: #241a02;
    }
  }

  .row {
    --title-justify: flex-start;

    flex-direction: row;
    gap: 6px;
    padding: 2px 4px 2px 8px;

    .title {
      flex: none;
      width: var(--title-column, 70px);
    }

    .level {
      flex: none;
      order: 1;
      width: 38px;
      font-size: 12px;
      text-align: right;
    }

    .well {
      flex: 1;
      min-width: 24px;
      max-width: none;
      height: 26px;
      min-height: 0;
      padding: 0 8px;
    }

    .meter {
      inset: calc(50% - 4px) 0;
    }

    .cap {
      inset: 3px auto;
      left: calc(var(--position) * 100%);
      width: 6px;
      height: auto;
      translate: -50% 0;
    }

    .buttons {
      flex: none;
      order: 1;
      width: auto;
    }

    button {
      flex: none;
      width: 26px;
    }
  }

  /* 橫向的一列太窄時先收起獨奏，再收起數值 */
  @container card (max-width: 220px) {
    .row .solo {
      display: none;
    }
  }

  @container card (max-width: 180px) {
    .row .level {
      display: none;
    }

    .row .title {
      flex: 0 1 var(--title-column, 70px);
    }
  }
</style>

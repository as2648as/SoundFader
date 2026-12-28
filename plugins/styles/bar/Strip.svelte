<!-- 直向的一支：名稱、數值、操作區、按鈕由上往下 -->
<script lang="ts">
  import type { FaderStyleProps } from '../../../ui/style-plugins/api.ts'
  import Title from '../../../ui/style-plugins/kit/Title.svelte'
  import Buttons from '../shared/Buttons.svelte'
  import type { Kind } from './options.ts'
  import Track from './Track.svelte'

  let { kind, ...props }: FaderStyleProps & { kind: Kind } = $props()

  const { channel, controls } = $derived(props)
</script>

<div
  class={[
    'strip',
    props.options.effects,
    { compact: channel.place !== 'single', master: channel.master, absent: channel.absent, overload: channel.overload },
  ]}
>
  <Title {channel} {controls} />
  <div class={['level', { silent: channel.silent }]} {@attach controls.level}>{channel.level}</div>
  <div class="fader"><Track {...props} {kind} /></div>
  <Buttons {...props} />
</div>

<style>
  .strip {
    --title-size: 13px;
    --title-shrink: 0;

    container: strip / inline-size;
    position: relative;
    isolation: isolate;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 12px 8px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--panel);

    &.master {
      border-color: rgb(223 230 242 / 0.33);
      background: var(--raise);
    }
  }

  .compact {
    gap: 9px;
    padding: 12px 4px 10px;
  }

  .absent {
    border-style: dashed;
  }

  .level {
    --level-width: 64px;

    display: grid;
    place-items: center;
    width: 100%;
    font-size: 15px;
    line-height: 22px;
    text-align: center;

    &.silent {
      opacity: 0.4;
      filter: saturate(0.2);
    }
  }

  .master .level {
    font-weight: 700;
  }

  .fader {
    flex: var(--fader-flex, 1 1 100px);
    width: 100%;
    height: var(--fader-height, auto);
    min-height: var(--fader-min, 100px);
  }

  @container content (max-width: 500px) {
    .strip:not(.compact) {
      padding-inline: 3px;
    }
  }

  @container card (max-width: 430px) {
    .strip {
      --title-size: 12px;

      padding-inline: 2px;
    }
  }

  @container panel (height < 520px) {
    .strip {
      --buttons-height: 26px;

      gap: 4px;
      padding-block: 6px;
    }
  }

  @container strip (max-width: 50px) {
    .level {
      font-size: 13px;
    }
  }

  /* 過載：完整特效整支泛紅；簡約只有紅框與紅字；關閉時只有音量表變色 */
  .strip.full {
    transition:
      border-color 0.3s,
      background-color 0.3s;

    &::after {
      content: '';
      position: absolute;
      inset: -1px;
      z-index: -1;
      border: 1px solid var(--hot);
      border-radius: inherit;
      background: rgb(255 93 119 / 0.22);
      opacity: 0;
      pointer-events: none;
      transition: opacity 0.7s ease-in-out;
    }

    .level {
      transition: color 0.7s ease-in-out;
    }

    &.overload {
      &::after {
        opacity: 1;
        transition-duration: 0.4s;
      }

      .level {
        transition-duration: 0.4s;
      }
    }
  }

  .strip.subtle.overload {
    border-color: var(--hot);
  }

  .strip.overload:not(.off) .level {
    color: var(--hot);
  }
</style>

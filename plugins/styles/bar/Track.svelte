<!-- 直條的操作區：刻度、色條、推桿帽與音量表 -->
<script lang="ts">
  import type { FaderStyleProps } from '../../../ui/style-plugins/api.ts'
  import { glow } from '../../../ui/style-plugins/kit/effects.ts'
  import Meter from '../../../ui/style-plugins/kit/Meter.svelte'
  import type { Kind } from './options.ts'

  let { channel, controls, meter, options, kind }: FaderStyleProps & { kind: Kind } = $props()

  const meterInside = $derived(kind !== 'beside')
  const split = $derived(options.channels === 'split')

  /** 刻度畫成背景，不替每條線建立元素。 */
  const ticks = $derived.by(() => {
    const line = 'linear-gradient(rgb(190 205 235 / 0.22), rgb(190 205 235 / 0.22))'
    return channel.ticks
      .map((tick) => {
        const place = `${((channel.horizontal ? tick : 1 - tick) * 100).toFixed(2)}%`
        return `${line} ${channel.horizontal ? `${place} 0 / 1px 100%` : `0 ${place} / 100% 1px`} no-repeat`
      })
      .join(', ')
  })
</script>

<div
  class={[
    'fader',
    { inside: 'inside', beside: 'beside', meter: 'first' }[kind],
    options.cap,
    {
      horizontal: channel.horizontal,
      compact: channel.place !== 'single',
      master: channel.master,
      silent: channel.silent,
      full: options.effects === 'full',
    },
  ]}
>
  <div class="well" style:--position={channel.position} {@attach controls.fader}>
    <span class="track">
      {#if meterInside}
        <span class="inner-meter"><Meter {channel} {meter} {split} /></span>
      {/if}
      {#if options.ticks}<span class="ticks" style:background={ticks}></span>{/if}
      {#if kind !== 'meter'}
        <span class="rail"><span class="fill" {@attach options.effects === 'full' && glow(meter)}></span></span>
      {/if}
      {#if channel.reach < 1}<span class="beyond" style:--reach={channel.reach}></span>{/if}
      <span class="zero" style:--zero={channel.zero}></span>
      <span class="cap"></span>
    </span>
  </div>
  {#if !meterInside}
    <span class={['outer-meter', { split }]}><Meter {channel} {meter} {split} /></span>
  {/if}
</div>

<style>
  /*
   * 推桿框 (.well) 與音量表是兩個獨立元件。
   * 行程 (.track) 上下內縮 --inset，推桿帽推到底也不會碰到框，各推桿的 0 dB 也會對齊。
   * 內縮寫成 padding，主程式才知道拖曳多遠是整段行程。
   */
  .fader {
    --inset: 20px;
    --well: 48px;
    --cap: 36px;
    --rail: 4px;
    --meter: 9px;

    display: flex;
    justify-content: center;
    gap: 12px;
    width: 100%;
    height: 100%;
  }

  .master {
    --well: 62px;
    --cap: 48px;
    --rail: 8px;
    --meter: 15px;
  }

  .compact {
    --inset: 19px;
    --well: 40px;
    --cap: 30px;
    --meter: 8px;

    gap: 10px;
  }

  .compact.master {
    --well: 50px;
    --cap: 38px;
    --meter: 12px;
  }

  .inside {
    --inset: 14px;
    --well: 62px;
    --cap: 48px;
    --meter: 16px;
    --offset: 4px;

    &.master {
      --well: 84px;
      --cap: 66px;
      --meter: 26px;
      --rail: 6px;
      --offset: 5px;
    }

    &.compact {
      --well: 54px;
      --cap: 42px;
      --meter: 14px;
    }

    &.compact.master {
      --well: 68px;
      --cap: 54px;
      --meter: 20px;
    }
  }

  .first {
    --inset: 12px;
    --well: 58px;
    --cap: 50px;
    --cap-length: 8px;
    --meter: 30px;

    &.master {
      --well: 80px;
      --cap: 72px;
      --cap-length: 10px;
      --meter: 46px;
    }

    &.compact {
      --well: 50px;
      --cap: 42px;
      --meter: 26px;
    }

    &.compact.master {
      --well: 64px;
      --cap: 56px;
      --meter: 36px;
    }
  }

  .well {
    position: relative;
    flex: none;
    width: var(--well);
    padding: var(--inset) 0;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: rgb(6 9 15 / 0.38);
    /* 維持一般箭頭游標，改以推桿帽變亮表示可以拖曳 */
    cursor: default;

    &:hover {
      border-color: rgb(150 172 214 / 0.42);
    }

    &:active {
      border-color: rgb(150 172 214 / 0.7);
    }

    &:is(:hover, :active, :focus-visible) .cap {
      filter: brightness(1.3);
    }
  }

  .track {
    position: relative;
    display: block;
    height: 100%;
  }

  .inner-meter {
    position: absolute;
    inset-block: 0;
    left: calc(50% - var(--meter) / 2 + var(--offset, 0px));
    width: var(--meter);
    border-radius: 3px;
  }

  /* 兩端和行程對齊，同一個 dB 才會在同一條線上；1px 是推桿框的外框 */
  .outer-meter {
    flex: none;
    width: var(--meter);
    margin-block: calc(var(--inset) + 1px);
    border-radius: 4px;

    &.split {
      width: calc(var(--meter) + 3px);
    }
  }

  .rail {
    position: absolute;
    inset-block: 0;
    left: calc(50% - var(--rail) / 2);
    width: var(--rail);
    border-radius: 4px;
    background: var(--groove);
  }

  .inside .rail {
    left: calc(50% - var(--meter) / 2 + var(--offset) - var(--rail) - 3px);
  }

  .fill {
    position: absolute;
    inset: calc((1 - var(--position)) * 100%) 0 0;
    border-radius: 4px;
    background: var(--channel);
    opacity: 0.7;
  }

  /* 刻度與 0 dB 線只畫在推桿兩側 */
  .ticks,
  .zero {
    --side: 6px;

    position: absolute;
    mask-image: linear-gradient(90deg, #000 var(--side), transparent 0 calc(100% - var(--side)), #000 0);
  }

  .ticks {
    inset: 0 4px;
  }

  .zero {
    inset-inline: 4px;
    top: calc((1 - var(--zero)) * 100%);
    height: 1px;
    background: rgb(190 205 235 / 0.55);
  }

  /* 推桿到不了的行程；蓋住它而不是改透明度，音量表才不必每次重畫 */
  .beyond {
    position: absolute;
    inset: calc(var(--inset) * -1) 0 calc(var(--reach) * 100%);
    border-radius: 7px 7px 0 0;
    background: rgb(15 20 30 / 0.72);
  }

  .cap {
    position: absolute;
    left: 50%;
    top: calc((1 - var(--position)) * 100%);
    width: var(--cap);
    translate: -50% -50%;
  }

  .silent {
    opacity: 0.4;
    filter: saturate(0.2);
  }

  /* 推桿帽造型。只改外觀，拖曳範圍是整個外框，所以變薄不影響操作 */
  .cap {
    --direction: 0deg;

    outline: 1px solid rgb(6 9 15 / 0.75);
  }

  .horizontal .cap {
    --direction: 90deg;
  }

  .glass:not(.first) {
    .cap {
      height: 10px;
      border-radius: 5px;
      background:
        linear-gradient(
          var(--direction),
          transparent calc(50% - 1px),
          var(--channel) 0 calc(50% + 1px),
          transparent 0
        ),
        rgb(222 233 255 / 0.24);
      box-shadow: inset 0 0 0 1px rgb(222 233 255 / 0.5);
    }

    &.master .cap {
      height: 12px;
      border-radius: 6px;
    }

    .well:is(:hover, :active) .cap {
      background:
        linear-gradient(
          var(--direction),
          transparent calc(50% - 1px),
          var(--channel) 0 calc(50% + 1px),
          transparent 0
        ),
        rgb(222 233 255 / 0.5);
    }

    &.horizontal .cap {
      width: 8px;
      height: var(--cap);
      border-radius: 4px;
    }
  }

  .line:not(.first) {
    .cap {
      height: 4px;
      border-radius: 2px;
      outline-width: 2px;
      background: var(--channel);
    }

    &.master .cap {
      height: 5px;
    }

    &.horizontal .cap {
      width: 4px;
      height: var(--cap);
    }
  }

  .arrows:not(.first) {
    .cap {
      height: 12px;
      outline: 0;
      background: linear-gradient(
        var(--direction),
        transparent calc(50% - 0.5px),
        rgb(235 242 255 / 0.75) 0 calc(50% + 0.5px),
        transparent 0
      );

      &::before,
      &::after {
        content: '';
        position: absolute;
        inset: 0 auto 0 0;
        width: 9px;
        background: var(--channel);
        clip-path: polygon(0 0, 100% 50%, 0 100%);
      }

      &::after {
        inset: 0 0 0 auto;
        clip-path: polygon(100% 0, 0 50%, 100% 100%);
      }
    }

    &.horizontal .cap {
      width: 10px;
      height: var(--cap);

      &::before {
        inset: 0 0 auto;
        width: auto;
        height: 6px;
        clip-path: polygon(0 0, 100% 0, 50% 100%);
      }

      &::after {
        inset: auto 0 0;
        width: auto;
        height: 6px;
        clip-path: polygon(50% 0, 100% 100%, 0 100%);
      }
    }
  }

  .first .cap {
    height: var(--cap-length);
    border: 1px solid var(--groove);
    border-radius: 3px;
    outline: 0;
    background: linear-gradient(var(--groove) 0 20%, var(--channel) 20% 80%, var(--groove) 80%);
  }

  .first.horizontal .cap {
    background: linear-gradient(90deg, var(--groove) 0 20%, var(--channel) 20% 80%, var(--groove) 80%);
  }

  /* 橫向：推桿在上、音量表在下 */
  .horizontal {
    --well: 26px;
    --cap: 18px;
    --cap-length: 14px;
    --meter: 5px;

    display: grid;
    justify-content: stretch;
    gap: 4px;
    height: auto;

    &.master {
      --well: 32px;
      --cap: 24px;
      --cap-length: 18px;
      --rail: 8px;
      --meter: 8px;
    }

    &.inside {
      --well: 32px;
      --cap: 22px;
      --rail: 3px;
      --meter: 8px;
      --offset: 3px;
    }

    &.inside.master {
      --well: 40px;
      --cap: 28px;
      --rail: 4px;
      --meter: 12px;
    }

    &.first {
      --well: 32px;
      --cap: 26px;
      --cap-length: 7px;
      --meter: 16px;
    }

    &.first.master {
      --well: 40px;
      --cap: 32px;
      --cap-length: 9px;
      --meter: 22px;
    }

    .well {
      width: auto;
      height: var(--well);
      padding: 0 calc(var(--cap-length) / 2 + 5px);
    }

    .inner-meter {
      inset: calc(50% - var(--meter) / 2 + var(--offset, 0px)) 0 auto;
      width: auto;
      height: var(--meter);
    }

    .outer-meter {
      display: block;
      width: auto;
      height: var(--meter);
      margin: 0 calc(var(--cap-length) / 2 + 6px);
      border-radius: 3px;

      &.split {
        height: calc(var(--meter) + 3px);
      }
    }

    .rail {
      inset: calc(50% - var(--rail) / 2) 0 auto;
      width: auto;
      height: var(--rail);
    }

    &.inside .rail {
      top: calc(50% - var(--meter) / 2 + var(--offset) - var(--rail) - 2px);
      left: 0;
    }

    .fill {
      inset: 0 calc((1 - var(--position)) * 100%) 0 0;
    }

    .ticks,
    .zero {
      --side: 4px;

      mask-image: linear-gradient(#000 var(--side), transparent 0 calc(100% - var(--side)), #000 0);
    }

    .ticks {
      inset: 3px 0;
    }

    .zero {
      inset: 3px auto 3px calc(var(--zero) * 100%);
      width: 1px;
      height: auto;
    }

    .beyond {
      inset: 0 calc((var(--cap-length) / 2 + 5px) * -1) 0 calc(var(--reach) * 100%);
      border-radius: 0 7px 7px 0;
    }

    .cap {
      top: 50%;
      left: calc(var(--position) * 100%);
      width: var(--cap-length);
      height: var(--cap);
    }
  }

  /* 直向推桿跟著 ChannelStrip 的寬度縮小 */
  @container strip (max-width: 90px) {
    .fader.master:not(.horizontal) {
      --well: 46px;
      --cap: 36px;
      --rail: 6px;
      --meter: 11px;

      gap: 9px;

      &.inside {
        --well: 64px;
        --cap: 52px;
        --meter: 20px;
      }

      &.first {
        --well: 60px;
        --cap: 52px;
        --meter: 36px;
      }
    }
  }

  @container strip (max-width: 68px) {
    .fader.master:not(.horizontal) {
      --well: 38px;
      --cap: 30px;
      --meter: 10px;

      &.inside {
        --well: 56px;
        --cap: 44px;
        --meter: 16px;
      }

      &.first {
        --well: 54px;
        --cap: 46px;
        --meter: 30px;
      }
    }
  }

  @container strip (max-width: 62px) {
    .fader:not(.master, .horizontal) {
      --well: 29px;
      --cap: 23px;
      --meter: 7px;

      gap: 8px;

      &.inside {
        --well: 44px;
        --cap: 34px;
        --meter: 11px;
      }

      &.first {
        --well: 42px;
        --cap: 36px;
        --meter: 20px;
      }
    }
  }

  @container strip (max-width: 46px) {
    .fader:not(.master, .horizontal):is(.inside, .first) {
      --well: 38px;
      --cap: 30px;
    }
  }

  .full .cap {
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.47);
  }

  .full.glass:not(.first) .cap {
    box-shadow: inset 0 0 0 1px rgb(222 233 255 / 0.5);
  }

  .full:is(.line, .arrows):not(.first) .cap {
    box-shadow: none;
  }
</style>

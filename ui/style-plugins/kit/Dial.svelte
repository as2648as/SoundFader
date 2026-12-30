<!-- 旋鈕本體。CSS 變數 --dial 是直徑，--dial-line 與 --dial-mark 是外圈與刻線的粗細和長度，小的旋鈕要粗一點；太窄時旋鈕縮小，佔用的高度不變 -->
<script lang="ts">
  import type { FaderStyleProps } from '../api.ts'

  let { channel, controls, meter }: FaderStyleProps = $props()

  /** 從 -135 度轉到 135 度，所以外圈最長是整圈的 75%。 */
  const angle = $derived(-135 + channel.position * 270)
  const arc = (part: number) => `${(part * 75).toFixed(2)} 100`
</script>

<div class="place">
  <div class={['dial', { silent: channel.silent, lit: channel.hovered || channel.dragging }]} {@attach controls.fader}>
    <svg viewBox="0 0 100 100" aria-hidden="true">
      <circle class="groove" cx="50" cy="50" r="44" pathLength="100" stroke-dasharray={arc(1)} />
      <circle
        class={['signal', { overload: channel.overload }]}
        cx="50"
        cy="50"
        r="44"
        pathLength="100"
        stroke-dasharray={arc(0)}
        {@attach meter.watch((level, circle) => circle.setAttribute('stroke-dasharray', arc(level)))}
      />
      {#if channel.reach < 1}
        <circle
          class="beyond"
          cx="50"
          cy="50"
          r="44"
          pathLength="100"
          stroke-dasharray={arc(1 - channel.reach)}
          stroke-dashoffset={-channel.reach * 75}
        />
      {/if}
    </svg>
    <span class="cap" style:rotate="{angle}deg"></span>
  </div>
</div>

<style>
  .place {
    display: grid;
    flex: none;
    place-items: center;
    width: min(100%, var(--dial));
    height: var(--dial);
  }

  .dial {
    /* 旋鈕比直條短很多，拖曳的距離另外指定才調得準 */
    --drag-length: 160px;

    position: relative;
    width: min(100%, var(--dial));
    aspect-ratio: 1;
    border-radius: 50%;
  }

  svg {
    display: block;
    width: 100%;
    height: 100%;
    rotate: 135deg;
  }

  circle {
    fill: none;
    stroke-width: var(--dial-line, 6);
  }

  .groove {
    stroke: var(--groove);
  }

  .signal {
    stroke: #1fae8f;

    &.overload {
      stroke: var(--hot);
    }
  }

  .beyond {
    stroke: rgb(255 255 255 / 0.12);
  }

  .cap {
    position: absolute;
    inset: 15%;
    border: 1px solid #46516a;
    border-radius: 50%;
    background: radial-gradient(circle at 50% 25%, #39435a, #1c2333);

    &::after {
      content: '';
      position: absolute;
      top: 7%;
      left: calc(50% - max(2.9%, 1px));
      width: max(5.8%, 2px);
      height: var(--dial-mark, 24%);
      border-radius: 2px;
      background: var(--channel);
    }
  }

  .lit .cap {
    filter: brightness(1.2);
  }

  .silent {
    .signal,
    .cap::after {
      opacity: 0.4;
      filter: saturate(0.2);
    }
  }
</style>

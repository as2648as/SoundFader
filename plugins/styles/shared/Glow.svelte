<!-- 過載時整支泛紅，只有完整特效才有。外層要有 position: relative、isolation: isolate 與 1px 的框線 -->
<script lang="ts">
  import type { FaderStyleProps } from '../../../ui/style-plugins/api.ts'

  let { channel, options }: Pick<FaderStyleProps, 'channel' | 'options'> = $props()
</script>

{#if options.effects === 'full'}<span class={['glow', { on: channel.overload }]}></span>{/if}

<style>
  .glow {
    position: absolute;
    inset: -1px;
    z-index: -1;
    border: 1px solid var(--hot);
    border-radius: inherit;
    background: rgb(255 93 119 / 0.22);
    /* 只是透明時每次更新音量仍會合成，推桿很多時看得出 CPU 變高 */
    visibility: hidden;
    opacity: 0;
    pointer-events: none;
    transition:
      opacity 0.7s ease-in-out,
      visibility 0.7s;

    &.on {
      visibility: visible;
      opacity: 1;
      transition-duration: 0.4s;
    }
  }
</style>

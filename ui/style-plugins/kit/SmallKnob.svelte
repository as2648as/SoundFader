<!-- 清單裡的小旋鈕。指著、拖曳或用鍵盤時，數值蓋在左邊的名稱上，不佔空間 -->
<script lang="ts">
  import type { FaderStyleProps } from '../api.ts'
  import Dial from './Dial.svelte'

  let props: FaderStyleProps = $props()

  const { channel } = $derived(props)
</script>

<div class={['small', { shown: channel.hovered || channel.dragging }]}>
  <Dial {...props} />
  <output>{channel.level}</output>
</div>

<style>
  .small {
    --dial: 28px;
    --dial-line: 7;
    --dial-mark: 34%;

    position: relative;
    display: grid;
    place-items: center;
  }

  output {
    position: absolute;
    top: 50%;
    right: calc(100% + 3px);
    z-index: 1;
    min-width: 40px;
    padding: 2px 6px;
    border-radius: 5px;
    background: #2b364b;
    box-shadow: 0 0 0 1px #4a5670;
    color: var(--text);
    font-size: 12px;
    line-height: 18px;
    text-align: right;
    white-space: nowrap;
    visibility: hidden;
    pointer-events: none;
    translate: 0 -50%;
  }

  .shown output,
  .small:has(:focus-visible) output {
    visibility: visible;
  }
</style>

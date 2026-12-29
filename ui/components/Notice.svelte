<script lang="ts">
  interface Props {
    text: string
    /** 顯示多久 (毫秒)。 */
    lasts?: number
    onclose: () => void
  }

  let { text, lasts = 6000, onclose }: Props = $props()

  /** 滑鼠指著時不收起。 */
  let held = $state(false)

  $effect(() => {
    if (held) return
    const timer = setTimeout(onclose, lasts)
    return () => clearTimeout(timer)
  })
</script>

<div
  class="notice"
  role="status"
  data-popup
  onpointerenter={() => (held = true)}
  onpointerleave={() => (held = false)}
>
  {text}
</div>

<style>
  .notice {
    position: fixed;
    right: 10px;
    bottom: var(--above-bar);
    z-index: 15;
    width: max-content;
    max-width: calc(100% - 20px);
    padding: 8px 14px;
    border: 1px solid var(--popup-line);
    border-radius: 10px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    font-size: 13px;
    animation: appear 0.2s ease-out;
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }
</style>

<script lang="ts">
  interface Props {
    text: string
    /** 可以直接做的事，例如復原。 */
    action?: { label: string; run: () => void }
    onclose: () => void
  }

  let { text, action, onclose }: Props = $props()

  const SHOWN_MS = 6000

  /** 滑鼠指著時不收起。 */
  let held = $state(false)

  $effect(() => {
    if (held) return
    const timer = setTimeout(onclose, SHOWN_MS)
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
  <span>{text}</span>
  {#if action}
    <button
      type="button"
      onclick={() => {
        action.run()
        onclose()
      }}>{action.label}</button
    >
  {/if}
</div>

<style>
  .notice {
    position: fixed;
    right: 10px;
    bottom: 49px;
    z-index: 15;
    display: flex;
    align-items: center;
    gap: 12px;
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

  button {
    flex: none;
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }
</style>

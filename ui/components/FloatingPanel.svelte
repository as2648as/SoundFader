<!-- 開在按鈕旁邊的一塊內容 -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { placeBeside } from '../layout/popup.ts'
  import { keepPlaced } from './placed.ts'

  interface Props {
    label: string
    /** 開啟它的按鈕。 */
    button: HTMLElement
    children: Snippet
  }

  let { label, button, children }: Props = $props()

  const position = (element: HTMLElement) =>
    keepPlaced(element, (popup, panel) => {
      const box = element.offsetParent!.getBoundingClientRect()
      const { left, top, width, height } = button.getBoundingClientRect()
      return placeBeside({ left: left - box.left, top: top - box.top, width, height }, popup, panel)
    })
</script>

<div
  class="popup scroll"
  data-popup
  role="dialog"
  aria-label={label}
  tabindex="-1"
  {@attach position}
  {@attach (element) => element.focus({ preventScroll: true })}
>
  {@render children()}
</div>

<style>
  .popup {
    position: absolute;
    z-index: 15;
    width: max-content;
    min-width: 200px;
    max-width: min(360px, calc(100% - 16px));
    max-height: calc(100% - 90px);
    padding: 10px 12px;
    border: 1px solid var(--popup-line);
    border-radius: 9px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    color: var(--text);
    font-size: 13px;
    white-space: normal;
    overflow: auto;
    outline: none;
  }
</style>

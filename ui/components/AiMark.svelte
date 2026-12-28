<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { AiMark } from '../state/ai-marks.ts'

  interface Props {
    mark: AiMark
    /** 分頁放不下標籤，只用底色。 */
    label?: boolean
  }

  let { mark, label = true }: Props = $props()

  /** 切換畫面後從原本的進度接著播，閃過的就停在最後的樣子。 */
  const age = $derived(Math.max(0, Date.now() - mark.since))
</script>

{#if mark.flash}<span class="tint" style:--age={`-${age}ms`}></span>{/if}
{#if label}<span class="tag" title={t('aiChanged')}>AI</span>{/if}

<style>
  .tint {
    position: absolute;
    inset: -1px;
    z-index: -1;
    border-radius: inherit;
    background: rgb(139 156 255 / 0.5);
    opacity: 0.4;
    pointer-events: none;
    animation: flash 0.8s ease-in-out var(--age) 3 both;
  }

  .tag {
    position: absolute;
    top: 4px;
    left: 4px;
    z-index: 3;
    padding: 2px 4px;
    border-radius: 4px;
    background: #8b9cff;
    color: #10142b;
    font: 700 10px/1 sans-serif;
    pointer-events: none;
  }

  @keyframes flash {
    0%,
    100% {
      opacity: 0.4;
    }

    50% {
      opacity: 1;
    }
  }
</style>

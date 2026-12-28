<script lang="ts">
  import type { LampView } from '../state/view.ts'

  /** 只有形狀與顏色；名稱與說明由使用的地方提供。 */
  let { state }: { state: LampView['state'] } = $props()
</script>

<i class="dot {state}"></i>

<style>
  .dot {
    display: block;
    flex: none;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: #35d08f;
    box-shadow:
      0 1px 2px rgb(0 0 0 / 0.53),
      0 0 5px rgb(53 208 143 / 0.4);
  }

  .offline {
    border: 1.5px dashed #9aa6ba;
    background: none;
    box-shadow: none;
  }

  .waiting {
    border: 2px solid #ffb454;
    background: none;
    box-shadow: none;
    animation: blink 1s infinite alternate;
  }

  .bad {
    background: var(--hot);
    box-shadow:
      0 1px 2px rgb(0 0 0 / 0.53),
      0 0 5px rgb(255 93 119 / 0.45);
  }

  .warning {
    background: var(--warn);
    box-shadow:
      0 1px 2px rgb(0 0 0 / 0.53),
      0 0 5px rgb(255 197 61 / 0.45);
  }

  @keyframes blink {
    to {
      opacity: 0.25;
    }
  }
</style>

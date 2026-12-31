<script lang="ts">
  import type { Jump } from '../state/api.ts'
  import type { MessageView } from '../state/view.ts'
  import MessageCard from './MessageCard.svelte'

  interface Props {
    message: MessageView
    language: string
    onbutton: (button: string) => Promise<'done' | 'confirm'>
    onjump: (target: Jump) => void
    /** 收起；訊息仍留在訊息視窗。 */
    onclose: () => void
  }

  let { message, language, onbutton, onjump, onclose }: Props = $props()

  const SHOWN_MS = 12_000
  let countdown: Animation | undefined

  /** 時間到就收起；由動畫計時，倒數條和實際時間才會一致。 */
  function startCountdown(bar: HTMLElement) {
    countdown = bar.animate([{ transform: 'scaleX(1)' }, { transform: 'scaleX(0)' }], {
      duration: SHOWN_MS,
      fill: 'forwards',
    })
    countdown.onfinish = () => onclose()
    return () => countdown?.cancel()
  }

  /** 滑鼠指上去時停住並補滿，移開後從頭倒數。 */
  function hold() {
    countdown?.pause()
    if (countdown) countdown.currentTime = 0
  }
</script>

<div
  class={['toast', message.level]}
  data-popup
  role="status"
  onpointerenter={hold}
  onpointerleave={() => countdown?.play()}
>
  <span class="bar" {@attach startCountdown}></span>
  <div class="content scroll"><MessageCard {message} {language} {onbutton} ondismiss={onclose} {onjump} /></div>
</div>

<style>
  .toast {
    position: absolute;
    right: 10px;
    bottom: var(--above-bar);
    z-index: 14;
    display: flex;
    flex-direction: column;
    width: min(360px, calc(100% - 20px));
    max-height: calc(100% - 100px);
    border: 1px solid var(--popup-line);
    border-radius: 10px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    overflow: hidden;
    animation: appear 0.2s ease-out;
  }

  .content {
    overflow: hidden auto;
    scrollbar-gutter: stable;
  }

  .bar {
    position: absolute;
    inset: 0 0 auto;
    height: 3px;
    background: var(--live);
    transform-origin: 0 50%;
  }

  .warning .bar {
    background: var(--warn);
  }

  @keyframes appear {
    from {
      opacity: 0;
      translate: 0 8px;
    }
  }
</style>

<script lang="ts">
  import { prefersReducedMotion } from 'svelte/motion'
  import { t } from '../i18n/index.svelte.ts'
  import type { ChannelEvents, ChannelView } from '../state/view.ts'
  import { useMeters } from './context.ts'

  interface Props {
    channel: ChannelView
    events: ChannelEvents
    soloButton: boolean
    /** 完整特效下，靜音鈕會明暗變化。 */
    breathing: boolean
    disabled: boolean
  }

  let { channel, events, soloButton, breathing, disabled }: Props = $props()

  const board = useMeters()
  const breathes = $derived(channel.muted === true && breathing && !prefersReducedMotion.current)

  const breathe = (element: HTMLElement) => board.breathe(element)
</script>

<div class="buttons">
  {#if channel.muted !== null}
    <button
      type="button"
      class="mute"
      aria-pressed={channel.muted}
      title={t('mute')}
      aria-label="{channel.title} {t('mute')}"
      {disabled}
      onclick={() => events.mute(channel.id, !channel.muted)}
      {@attach breathes && breathe}
    >
      M
    </button>
  {/if}
  {#if soloButton && !channel.isMaster}
    <button
      type="button"
      class="solo"
      aria-pressed={channel.soloed}
      title={t('soloHint')}
      aria-label="{channel.title} {t('solo')}"
      {disabled}
      onclick={() => events.solo(channel.id, !channel.soloed)}
    >
      S
    </button>
  {/if}
</div>

<style>
  .buttons {
    display: flex;
    gap: var(--buttons-gap, 6px);
    width: 100%;
  }

  button {
    flex: 1;
    min-width: 0;
    min-height: var(--buttons-height, 30px);
    padding: 0;
  }

  /* 整組鎖定時已經變淡，按鈕不再另外變淡 */
  button:disabled {
    opacity: 1;
  }

  .mute[aria-pressed='true'] {
    border-color: var(--hot);
    background: var(--hot);
    color: #23040a;
    font-weight: 700;
  }

  .solo[aria-pressed='true'] {
    border-color: var(--solo);
    background: var(--solo);
    color: #241a02;
    font-weight: 700;
  }

  @container strip (max-width: 62px) {
    .buttons {
      gap: 3px;
    }

    button {
      font-size: 12px;
    }
  }

  @container card (max-width: 200px) {
    .solo {
      display: none;
    }
  }
</style>

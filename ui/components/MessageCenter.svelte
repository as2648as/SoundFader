<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { Jump } from '../state/api.ts'
  import type { MessageView } from '../state/view.ts'
  import MessageCard from './MessageCard.svelte'

  interface Props {
    messages: MessageView[]
    language: string
    onbutton: (message: string, button: string) => Promise<'done' | 'confirm'>
    ondismiss: (message: string) => void
    onjump: (target: Jump) => void
    onclear: () => void
  }

  let { messages, language, onbutton, ondismiss, onjump, onclear }: Props = $props()
</script>

<div class="center" data-popup role="dialog" aria-label={t('messages')}>
  <header>
    <span>{t('messages')}</span>
    {#if messages.length > 0}<button type="button" onclick={onclear}>{t('clearMessages')}</button>{/if}
  </header>
  <div class="list scroll">
    {#each messages as message (message.id)}
      <div class="message">
        <MessageCard
          {message}
          {language}
          {onjump}
          onbutton={(button) => onbutton(message.id, button)}
          ondismiss={() => ondismiss(message.id)}
        />
      </div>
    {:else}
      <p>{t('noMessages')}</p>
    {/each}
  </div>
</div>

<style>
  .center {
    position: absolute;
    right: 10px;
    bottom: var(--above-bar);
    z-index: 17;
    display: flex;
    flex-direction: column;
    width: min(360px, calc(100% - 20px));
    max-height: calc(100% - 90px);
    border: 1px solid var(--popup-line);
    border-radius: 10px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 24px;
    border-bottom: 1px solid var(--line);
    font-weight: 600;

    button {
      min-height: 26px;
      padding: 1px 9px;
      font-size: 12px;
    }
  }

  .list {
    overflow: hidden auto;
    scrollbar-gutter: stable;
  }

  /* 右邊加上捲軸的 10px，和左邊相同 */
  .message + .message::before {
    content: '';
    display: block;
    height: 1px;
    margin: 0 14px 0 24px;
    background: var(--line);
  }

  p {
    margin: 0;
    padding: 22px 14px 22px 24px;
    color: var(--dim);
    text-align: center;
  }
</style>

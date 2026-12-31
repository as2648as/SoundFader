<script lang="ts">
  import { onDestroy } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { fullTime, shortTime, systemHourCycle } from '../layout/time.ts'
  import type { Jump } from '../state/api.ts'
  import type { MessageView } from '../state/view.ts'
  import { Confirming } from './confirming.svelte.ts'
  import Progress from './Progress.svelte'

  interface Props {
    message: MessageView
    language: string
    /** 回傳 `confirm` 時，要再按一次才會執行。 */
    onbutton: (button: string) => Promise<'done' | 'confirm'>
    ondismiss: () => void
    onjump: (target: Jump) => void
  }

  let { message, language, onbutton, ondismiss, onjump }: Props = $props()

  const FIRST_ITEMS = 5
  /** 提案剛出現或內容剛改變時先不能同意，避免原本要按別的地方卻按到它。 */
  const ACCEPT_DELAY_MS = 600
  const hourCycle = systemHourCycle()

  let expanded = $state(false)
  const confirming = new Confirming()
  onDestroy(() => confirming.stop())

  const content = $derived(JSON.stringify([message.body, message.items]))
  let canAccept = $state(false)
  $effect(() => {
    void content
    canAccept = false
    const timer = setTimeout(() => (canAccept = true), ACCEPT_DELAY_MS)
    return () => clearTimeout(timer)
  })

  async function press(button: string) {
    if ((await onbutton(button)) === 'confirm') confirming.start(button)
    else confirming.stop()
  }

  const items = $derived(expanded ? message.items : message.items.slice(0, FIRST_ITEMS))
</script>

<article class={message.level}>
  <i></i>
  <div class="text">
    <header>
      <b>{message.title}</b>
      <time datetime={new Date(message.time).toISOString()} title={fullTime(message.time, language, hourCycle)}>
        {shortTime(message.time, Date.now(), language, hourCycle)}
      </time>
      <button type="button" class="dismiss" aria-label={t('close')} onclick={ondismiss}>✕</button>
    </header>
    {#if message.body}<div class="body">{message.body}</div>{/if}
  </div>
  {#if items.length > 0}
    <ul>
      {#each items as { title, body, target }}
        <li>
          {#if target}
            <button type="button" class="link" onclick={() => onjump(target)}>{title}</button>
          {:else}
            <b>{title}</b>
          {/if}
          {#if body}<span>{body}</span>{/if}
        </li>
      {/each}
    </ul>
    {#if items.length < message.items.length}
      <button type="button" class="link" onclick={() => (expanded = true)}>
        {t('showAll', { count: message.items.length })}
      </button>
    {/if}
  {/if}
  {#if message.progress !== null}<Progress percent={message.progress} />{/if}
  {#if message.buttons.length > 0}
    <div class="buttons">
      {#each message.buttons as { id, label, primary } (id)}
        <button type="button" class={{ primary }} disabled={id === 'accept' && !canAccept} onclick={() => press(id)}>
          {id === confirming.id ? t('pressAgain') : label}
        </button>
      {/each}
    </div>
  {/if}
</article>

<style>
  /* 圓點自己一欄，其他都從標題的左邊對齊。放它的地方固定留出捲軸的 10px，右邊加起來才和左邊相同 */
  article {
    display: grid;
    grid-template-columns: 8px minmax(0, 1fr);
    gap: 16px 10px;
    padding: 22px 14px 22px 24px;
    font-size: 13px;
    line-height: 20px;
    overflow-wrap: anywhere;
    text-wrap: pretty;

    > :global(:not(i)) {
      grid-column: 2;
    }
  }

  .text {
    display: grid;
    gap: 8px;
  }

  header {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    /* 關閉按鈕按得到的範圍超出右邊界，圖案才對齊 */
    margin-right: -6px;

    b {
      flex: 1;
      min-width: 0;
      font-weight: 600;
    }
  }

  i {
    width: 8px;
    height: 8px;
    margin-top: 6px;
    border-radius: 50%;
    background: var(--live);
  }

  .warning i {
    background: var(--warn);
  }

  time {
    flex: none;
    color: var(--dim);
    font-size: 12px;
  }

  .dismiss {
    flex: none;
    width: 26px;
    min-height: 26px;
    margin: -3px 0;
    padding: 0 5px 0 0;
    border-color: transparent;
    background: none;
    color: var(--dim);
    text-align: right;
  }

  .body {
    max-height: 200px;
    margin-right: -10px;
    color: var(--dim);
    /* 更新內容一行一項 */
    white-space: pre-line;
    overflow: auto;
    scrollbar-gutter: stable;
  }

  /* 同一組用一條線連起來 */
  ul {
    display: grid;
    gap: 10px;
    margin: 0;
    padding: 0 0 0 10px;
    border-left: 2px solid var(--line);
    list-style: none;

    &:has(span) {
      gap: 12px;
    }
  }

  li {
    b {
      display: block;
      font-weight: 600;
    }

    span {
      display: block;
      color: var(--dim);
      font-size: 12px;
      line-height: 18px;
    }
  }

  .link {
    display: block;
    justify-self: start;
    max-width: 100%;
    min-height: 0;
    padding: 0;
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--live);
    font-weight: 600;
    line-height: 20px;
    text-align: left;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;

    button {
      min-height: 28px;
      padding: 2px 12px;
      font-size: 12px;
    }
  }
</style>

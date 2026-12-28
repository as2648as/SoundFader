<script lang="ts">
  import { onMount, type Snippet } from 'svelte'
  import { dialogs } from './dialogs.svelte.ts'

  interface Props {
    title: string
    children: Snippet
    /** 按鈕；要先取得焦點的加上 autofocus。 */
    actions: Snippet
    /** 按 Esc 時執行。 */
    onclose: () => void
  }

  let { title, children, actions, onclose }: Props = $props()

  const id = $props.id()

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return
    // 只關閉這個視窗，不能連後面的畫面一起離開
    event.preventDefault()
    onclose()
  }

  const open = (dialog: HTMLDialogElement) => dialog.showModal()

  onMount(() => {
    dialogs.count++
    return () => void dialogs.count--
  })
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog aria-labelledby={id} {onkeydown} {@attach open}>
  <h2 {id}>{title}</h2>
  {@render children()}
  <div class="actions">{@render actions()}</div>
</dialog>

<style>
  dialog {
    width: min(400px, calc(100% - 32px));
    max-width: none;
    max-height: calc(100% - 32px);
    padding: 18px 20px;
    border: 1px solid var(--popup-line);
    border-radius: 10px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    color: var(--text);
    line-height: 1.6;
    overflow: auto;

    &::backdrop {
      background: rgb(6 9 15 / 0.66);
    }
  }

  h2 {
    margin: 0 0 10px;
    font-size: 16px;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
    margin-top: 14px;

    :global(.primary) {
      border-color: var(--live);
      background: var(--live);
      color: var(--on-live);
      font-weight: 600;
    }
  }
</style>

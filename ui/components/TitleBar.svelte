<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'

  interface Props {
    maximized: boolean
    onminimize: () => void
    ontogglemaximize: () => void
    onclose: () => void
  }

  let { maximized, onminimize, ontogglemaximize, onclose }: Props = $props()

  const buttons = $derived([
    { label: t('minimize'), path: 'M0 5.5h10', onclick: onminimize },
    {
      label: maximized ? t('restore') : t('maximize'),
      path: maximized ? 'M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2' : 'M.5.5h9v9h-9z',
      onclick: ontogglemaximize,
    },
    { label: t('close'), path: 'M0 0l10 10M10 0L0 10', onclick: onclose },
  ])
</script>

<header class="window-drag">
  <span class="logo">Sound<span class="accent">Fader</span></span>
  <div class="buttons window-no-drag">
    {#each buttons as { label, path, onclick }}
      <!-- 視窗按鈕和系統標題列一樣不排進 Tab 順序，鍵盤用 Alt + 空白鍵 -->
      <button type="button" tabindex="-1" title={label} aria-label={label} {onclick}>
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d={path} /></svg>
      </button>
    {/each}
  </div>
</header>

<style>
  header {
    display: flex;
    flex: none;
    align-items: center;
    height: 38px;
    padding-left: 12px;
    border-bottom: 1px solid var(--line);
  }

  .logo {
    font-size: 16px;
    font-weight: 700;
  }

  .accent {
    color: var(--live);
  }

  .buttons {
    display: flex;
    align-self: stretch;
    margin-left: auto;
  }

  button {
    display: grid;
    place-items: center;
    width: 46px;
    min-height: 0;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: none;
    cursor: default;
  }

  button:hover {
    background: rgb(255 255 255 / 0.11);
  }

  button:last-child:hover {
    background: #c42b1c;
    color: #fff;
  }

  svg {
    fill: none;
    stroke: currentColor;
  }
</style>

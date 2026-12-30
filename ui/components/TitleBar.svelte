<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'

  interface Props {
    maximized: boolean
    /** 視窗保持在最上層；還沒連到核心時是 null，不顯示圖釘。 */
    pinned: boolean | null
    onpin: (pinned: boolean) => void
    onminimize: () => void
    ontogglemaximize: () => void
    onclose: () => void
  }

  let { maximized, pinned, onpin, onminimize, ontogglemaximize, onclose }: Props = $props()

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
    {#if pinned !== null}
      <button
        type="button"
        class="pin"
        aria-pressed={pinned}
        title={t('alwaysOnTop')}
        aria-label={t('alwaysOnTop')}
        onclick={() => onpin(!pinned)}
      >
        <!-- Material Design Icons (Apache-2.0) 的 pin -->
        <svg width="15" height="15" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M16,12V4H17V2H7V4H8V12L6,14V16H11.2V22H12.8V16H18V14L16,12Z" />
        </svg>
      </button>
    {/if}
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
    background: var(--bar);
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

  .pin {
    color: var(--dim);

    svg {
      rotate: 45deg;
      fill: currentColor;
      stroke: none;
    }

    &:focus-visible {
      outline-offset: -2px;
    }

    &[aria-pressed='true'] {
      background: color-mix(in srgb, var(--live) 18%, transparent);
      color: var(--live);

      svg {
        rotate: none;
      }
    }
  }
</style>

<script lang="ts">
  interface Props {
    maximized: boolean
    onminimize: () => void
    ontogglemaximize: () => void
    onclose: () => void
  }

  let { maximized, onminimize, ontogglemaximize, onclose }: Props = $props()
</script>

<header class="window-drag">
  <span class="logo">Sound<span class="accent">Fader</span></span>
  <div class="buttons window-no-drag">
    <button type="button" aria-label="最小化" onclick={onminimize}>
      <svg width="10" height="10" aria-hidden="true"><path d="M0 5.5h10" /></svg>
    </button>
    <button type="button" aria-label={maximized ? '還原' : '最大化'} onclick={ontogglemaximize}>
      <svg width="10" height="10" aria-hidden="true">
        <path d={maximized ? 'M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2' : 'M.5.5h9v9h-9z'} />
      </svg>
    </button>
    <button type="button" class="close" aria-label="關閉" onclick={onclose}>
      <svg width="10" height="10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" /></svg>
    </button>
  </div>
</header>

<style>
  header {
    display: flex;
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
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
  }

  button:hover {
    background: rgb(255 255 255 / 0.11);
  }

  .close:hover {
    background: #c42b1c;
    color: #fff;
  }

  svg {
    fill: none;
    stroke: currentColor;
  }
</style>

<!-- 第一次開啟：選插件；有需要挑選推桿的插件時，再確認名稱與推桿。 -->
<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import { Setup } from '../state/setup.svelte.ts'
  import FaderPage from './FaderPage.svelte'
  import PluginList from './PluginList.svelte'

  let { panel }: { panel: Panel } = $props()

  // 面板在開啟時就決定，之後不會更換
  // svelte-ignore state_referenced_locally
  const setup = new Setup(panel)

  /** 換頁後從標題開始讀，才不會停在已經消失的按鈕。 */
  let moved = false
  function goTo(page: Setup['page']) {
    if (page === 'faders') setup.confirm()
    moved = true
    setup.failed = false
    setup.page = page
  }
  const focusTitle = (title: HTMLElement) => {
    if (moved) title.focus({ preventScroll: true })
  }
</script>

<div class="setup" data-setup={setup.page}>
  {#key setup.page}
    <div class="scroll page">
      <div class="content">
        {#if setup.page === 'plugins'}
          <h2 tabindex="-1" {@attach focusTitle}>{t('setupTitle')}</h2>
          <small>{t('setupIntro')}</small>
          <PluginList {panel} {setup} />
        {:else}
          <h2 tabindex="-1" {@attach focusTitle}>{t('setupFaders')}</h2>
          <FaderPage {panel} {setup} />
        {/if}
      </div>
    </div>
  {/key}
  {#if setup.failed}<p class="failed" role="alert">{t('setupFailed')}</p>{/if}
  <div class="actions">
    {#if setup.page === 'faders'}
      <button type="button" disabled={setup.busy} onclick={() => goTo('plugins')}>{t('back')}</button>
      <button
        type="button"
        class="primary"
        disabled={setup.busy || setup.picked.length === 0}
        onclick={() => setup.finish(true)}
      >
        {t('setupCreate', { count: setup.picked.length })}
      </button>
      <!-- 還在找時，之後找到的不會跟著隱藏 -->
      <button type="button" disabled={setup.busy || setup.searching} onclick={() => setup.finish(false)}>{t('setupLater')}</button>
    {:else}
      <button
        type="button"
        class="primary"
        disabled={setup.busy || !setup.canContinue}
        onclick={() => (setup.hasFaderPage ? goTo('faders') : setup.finish(true))}
      >
        {t(setup.hasFaderPage ? 'next' : 'setupStart')}
      </button>
    {/if}
  </div>
</div>

<style>
  .setup {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .page {
    container: setup / inline-size;
    display: flex;
    flex: 1;
    min-height: 0;
    padding: 22px 24px;
    overflow: hidden auto;
  }

  .content {
    width: 100%;
    max-width: 560px;
    margin: 0 auto;

    :global(small) {
      color: var(--text);
      font-size: 12px;
    }

    :global(h3) {
      margin: 20px 0 4px;
      font-size: 14px;
    }

    :global(input[type='checkbox']) {
      flex: none;
      width: 18px;
      height: 18px;
      min-height: 0;
      margin: 0;
      accent-color: var(--live);
    }
  }

  h2 {
    margin: 0 0 6px;
    font-size: 18px;

    &:focus {
      outline: none;
    }
  }

  .actions {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 12px 24px;
    border-top: 1px solid var(--line);
  }

  .failed {
    margin: 0;
    padding: 8px 24px;
    color: var(--warn);
    text-align: center;
  }
</style>

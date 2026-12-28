<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'

  /** 到 100 之後就會重新啟動。 */
  let { percent }: { percent: number } = $props()

  const label = $derived(percent < 100 ? t('updateDownloading', { percent }) : t('updateInstalling'))
</script>

<div class="progress">
  <progress max="100" value={percent} aria-label={label}></progress>
  <small>{label}</small>
</div>

<style>
  .progress {
    display: grid;
    gap: 4px;
  }

  progress {
    width: 100%;
    height: 4px;
    border-radius: 2px;
    background: var(--line);
    appearance: none;
    overflow: hidden;

    &::-webkit-progress-bar {
      background: none;
    }

    &::-webkit-progress-value {
      background: var(--live);
    }
  }

  small {
    color: var(--dim);
    font-size: 12px;
  }
</style>

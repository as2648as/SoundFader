<!-- 推桿樣式的按鈕，目前的點亮；排法面板、插件頁與編輯側欄共用 -->
<script lang="ts">
  import { locale } from '../i18n/index.svelte.ts'
  import { textOf } from '../layout/arranging.ts'
  import type { ReadyStyle } from '../style-plugins/api.ts'

  interface Props {
    label: string
    styles: readonly ReadyStyle[]
    /** 目前使用的樣式，不一定在 `styles` 裡。 */
    value: string
    onchoose: (id: string) => void
  }

  let { label, styles, value, onchoose }: Props = $props()
</script>

<div class="choices" role="group" aria-label={label}>
  {#each styles as { id, name } (id)}
    <button type="button" aria-pressed={id === value} onclick={() => onchoose(id)}>{textOf(name, locale.current)}</button>
  {/each}
</div>

<style>
  .choices {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
  }

  button {
    min-height: 32px;
    padding: 4px 6px;
    font-size: 13px;
    overflow-wrap: anywhere;

    &[aria-pressed='true'] {
      border-color: var(--live);
      background: color-mix(in srgb, var(--live) 14%, transparent);
    }
  }
</style>

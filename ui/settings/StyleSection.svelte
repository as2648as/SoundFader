<!-- 插件頁的推桿樣式：選全部推桿的樣式、改它的選項並預覽 -->
<script lang="ts">
  import SettingFields from '../components/SettingFields.svelte'
  import StyleChoices from '../components/StyleChoices.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { ReadyStyle } from '../style-plugins/api.ts'
  import FaderPreview from './FaderPreview.svelte'

  interface Props {
    panel: Panel
    /** 這個插件提供的；目前使用的不一定在裡面。 */
    styles: readonly ReadyStyle[]
  }

  let { panel, styles }: Props = $props()

  const current = $derived(styles.find(({ id }) => id === panel.style.id))
  /** 預覽的狀態；空的是正常。 */
  let preview = $state('')

  function choose(id: string) {
    preview = ''
    panel.chooseStyle(id)
  }
</script>

<div class="section" data-wide={current ? '' : undefined}>
  <div class="choices">
    <h3>{t('faderStyle')}</h3>
    <StyleChoices label={t('faderStyle')} {styles} value={panel.style.id} onchoose={choose} />
    {#if current}
      {#key current.id}
        <SettingFields
          fields={current.options}
          values={panel.styleOptionsOf(current)}
          say={panel.say}
          live
          onchange={(id, value) => {
            preview = current.options?.find((option) => option.id === id)?.preview ?? preview
            panel.setStyleOption(id, value)
          }}
        />
      {/key}
    {/if}
  </div>
  {#if current}<FaderPreview {panel} style={current} bind:state={preview} />{/if}
</div>

<style>
  .section {
    margin-top: 24px;

    &[data-wide] {
      display: grid;
      grid-template-columns: minmax(0, 1fr) minmax(224px, 45%);
      align-items: start;
      gap: 20px;
    }
  }

  .choices > :global(h3:first-child) {
    margin-top: 0;
  }

  @container pane (max-width: 440px) {
    .section[data-wide] {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
  }
</style>

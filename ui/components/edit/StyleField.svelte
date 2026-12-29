<!-- 單獨指定這一支推桿的樣式；選項仍然是那種樣式共用的 -->
<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Fader } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import StyleChoices from '../StyleChoices.svelte'
  import Section from './Section.svelte'

  let { editor, fader }: { editor: Editor; fader: Fader } = $props()

  const title = $derived(t(fader.master ? 'masterStyle' : 'ownStyle'))
  const { styles, used, unusable, shared } = $derived(editor.host.styleField(fader.style))

  const update = (style: string | null) => void editor.updateFader(fader.id, { style })
</script>

<Section {title}>
  <StyleChoices
    label={title}
    {styles}
    value={used}
    onchoose={(id) => {
      // 沒有單獨指定時，再選目前用的那一種不算指定
      if (fader.style !== null || id !== used) update(id)
    }}
  />
  {#if unusable}<small role="status">{t('styleUnusable', unusable)}</small>{/if}
  {#if fader.style !== null}
    <button type="button" class="clear" onclick={() => update(null)}>
      {t('clearStyle')}<small>{t('clearStyleTo', { name: shared })}</small>
    </button>
  {/if}
</Section>

<style>
  .clear {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0 12px;
    width: 100%;
    min-height: 32px;
    margin-top: 6px;
    padding: 4px 10px;
    font-size: 13px;
    text-align: left;

    small {
      color: var(--dim);
      font-size: 12px;
    }
  }
</style>

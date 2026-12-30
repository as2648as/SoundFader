<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Fader } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import Section from './Section.svelte'
  import SourcePicker from './SourcePicker.svelte'

  let { editor, fader }: { editor: Editor; fader: Fader } = $props()

  const { host } = $derived(editor)
  const group = $derived(host.data().groups[fader.group])

  /** 變更中的來源；null 是還沒選。按套用才送出，選到一半就送出會在軟體裡留下多餘的路由。 */
  let draft = $state<string | null>(null)
  let changing = $state(false)

  function start() {
    draft = fader.source
    changing = true
  }

  async function apply() {
    if ((await editor.updateFader(fader.id, { source: draft! })) !== null) changing = false
  }
</script>

<Section title={t('controls')}>
  <div>{fader.defaultNames.map(host.say).join()} → {host.groupName(group)}</div>
  {#if changing}
    <div class="picker">
      <SourcePicker {editor} {group} own={fader.id} source={draft} onchange={(source) => (draft = source)} />
    </div>
    <!-- 套用只換這支推桿控制的路由，不會中斷原本的 -->
    {#if !fader.removable && draft && draft !== fader.source}<small class="warning">{t('oldSourceStays')}</small>{/if}
    <div class="buttons">
      <button type="button" class="primary" disabled={!draft} onclick={apply}>{t('apply')}</button>
      <button type="button" onclick={() => (changing = false)}>{t('cancel')}</button>
    </div>
  {:else}
    {#if fader.removable}<small class="warning">{t('newRouteHint')}</small>{/if}
    <div class="buttons">
      {#if fader.removable}
        <button
          type="button"
          class="primary"
          disabled={!group.online}
          onclick={() => void editor.updateFader(fader.id, { source: fader.source! })}
        >
          {t('reconnect')}
        </button>
      {/if}
      <button type="button" disabled={!group.online} onclick={start}>{t('changeSource')}</button>
    </div>
  {/if}
</Section>

<style>
  .picker {
    margin-top: 6px;
  }

  .buttons {
    display: flex;
    gap: 6px;
    margin-top: 12px;
  }

  .warning {
    color: #ffd08a !important;
  }
</style>

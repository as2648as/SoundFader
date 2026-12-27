<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import { allPairs, defaultPairs, dropsRoutes } from '../../layout/routes.ts'
  import type { Fader, Route } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import Section from './Section.svelte'
  import SourcePicker from './SourcePicker.svelte'

  let { editor, fader }: { editor: Editor; fader: Fader } = $props()

  const { host } = $derived(editor)
  const group = $derived(host.data().groups[fader.group])
  const names = $derived(fader.defaultNames.map(host.say).join(' + '))

  /** 開始變更時的接法，用來判斷原本的來源是否會被換掉。 */
  let original = $state.raw<Route[]>([])
  /** 變更中的來源，按套用才送出；選到一半就送出會在軟體裡留下多餘的路由。 */
  let draft = $state.raw<Route[] | null>(null)

  /** 沒有指定聲道的，換成實際的接法才能在畫面上修改。 */
  function start() {
    original = fader.routes.map(({ source, channels }) => {
      if (channels.length > 0) return { source, channels }
      const from = host.data().sources.find(({ id }) => id === source)?.channels.map(({ id }) => id) ?? []
      const to = group.channels.map(({ id }) => id)
      return { source, channels: defaultPairs(from, to, []) ?? allPairs(from, to) }
    })
    draft = original
  }

  async function apply() {
    if ((await editor.updateFader(fader.id, { routes: draft! })) !== null) draft = null
  }
</script>

<Section title={t('controls')}>
  {#if fader.routes.length > 0}
    <div>{names} → {host.groupName(group)}</div>
  {:else}
    <small class="unbound">{t('noSource')}</small>
  {/if}
  {#if draft}
    <div class="picker">
      <SourcePicker {editor} {group} own={fader.id} routes={draft} onchange={(routes) => (draft = routes)} />
    </div>
    <!-- 套用只換這支推桿控制的路由，不會中斷原本的 -->
    {#if draft.length > 0 && dropsRoutes(original, draft)}<small class="warning">{t('oldSourceStays')}</small>{/if}
    <div class="buttons">
      <button type="button" class="primary" onclick={apply}>{t('apply')}</button>
      <button type="button" onclick={() => (draft = null)}>{t('cancel')}</button>
    </div>
  {:else}
    <div class="buttons">
      <button type="button" disabled={!group.online || group.channels.length === 0} onclick={start}>
        {t('changeSource')}
      </button>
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

  .unbound,
  .warning {
    color: #ffd08a !important;
  }
</style>

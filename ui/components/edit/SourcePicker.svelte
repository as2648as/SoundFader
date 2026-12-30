<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { t } from '../../i18n/index.svelte.ts'
  import type { Group, Source } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import Meter from '../Meter.svelte'

  interface Props {
    editor: Editor
    group: Group
    source: string | null
    /** 正在變更來源的推桿；它自己的來源可以選回來。 */
    own?: string
    onchange: (source: string | null) => void
  }

  let { editor, group, source, own, onchange }: Props = $props()

  const { host } = $derived(editor)
  const sources = $derived(host.data().sources.filter(({ plugin }) => plugin === group.plugin))
  const picked = $derived(sources.find(({ id }) => id === source))
  /** 已經接通的路由都有推桿，所以沒有推桿的來源就是還沒接通。 */
  const isNew = $derived(source !== null && host.data().faders[own ?? '']?.source !== source)

  /** 不能選的原因；同一條路由有兩支推桿會互相覆蓋。 */
  function blocked({ id, availability }: Source): string | null {
    const user = Object.values(host.data().faders).find(
      (fader) => fader.group === group.id && fader.source === id && fader.id !== own,
    )
    if (user) return t(user.hidden ? 'hiddenFader' : 'hasFader')
    return availability === 'absent' ? t('unavailableSource') : null
  }

  /** 轉成文字比較，音量改變時才不會重新訂閱。 */
  const metered = $derived(
    sources
      .filter(({ meters }) => meters > 0)
      .map(({ id }) => id)
      .join('\n'),
  )
  $effect(() => {
    const ids = metered.split('\n').filter(Boolean)
    untrack(() => editor.watchSources(ids))
  })
  onDestroy(() => editor.watchSources([]))
</script>

<div class="tiles">
  {#each sources as item (item.id)}
    {const reason = $derived(blocked(item))}
    <button
      type="button"
      aria-pressed={item.id === source}
      disabled={reason !== null}
      onclick={() => onchange(item.id === source ? null : item.id)}
    >
      {host.say(item.name)}
      <span class="meter">
        {#if item.meters > 0}<Meter id={item.id} />{/if}
      </span>
      <small>{reason ?? '\u00a0'}</small>
    </button>
  {/each}
</div>

{#if picked}
  <div class="summary">
    {t('routeSummary', { source: host.say(picked.name), group: host.groupName(group) })}
    {#if isNew}<small class="new">{t('newRouteHint')}</small>{/if}
  </div>
{/if}

<style>
  .meter {
    display: block;
    width: 100%;
    height: 4px;
    margin-top: 3px;
    border-radius: 2px;
  }

  small {
    display: block;
    color: var(--dim);
    font-size: 12px;
  }

  .summary {
    margin-top: 10px;
    padding: 8px 10px;
    border: 1px solid var(--line);
    border-radius: 6px;
  }

  .new {
    color: #ffd08a;
  }
</style>

<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { t } from '../../i18n/index.svelte.ts'
  import {
    allPairs,
    channelSuffix,
    defaultPairs,
    directPairs,
    overlap,
    samePairs,
    togglePair,
    type Pair,
  } from '../../layout/routes.ts'
  import type { Group, Route, Source } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import Meter from '../Meter.svelte'

  interface Props {
    editor: Editor
    group: Group
    route: Route | null
    /** 正在變更來源的推桿；它自己用到的聲道不算已有推桿。 */
    own?: string
    onchange: (route: Route | null) => void
  }

  let { editor, group, route, own, onchange }: Props = $props()

  const { host } = $derived(editor)
  const sources = $derived(host.data().sources.filter((source) => source.plugin === group.plugin))
  const targets = $derived(group.channels.map(({ id }) => id))
  const picked = $derived(sources.find(({ id }) => id === route?.source))
  const chosen = $derived(route?.channels ?? [])

  let advanced = $state(false)
  /** 選的路由在軟體裡有沒有；不能確定時是 null，例如裝置不在；還沒問到是 undefined。 */
  let exists = $state.raw<boolean | null | undefined>()

  const channelsOf = (source: Source) => source.channels.map(({ id }) => id)

  /** 其他推桿已經用掉的聲道；同一條路由有兩支推桿會互相覆蓋。 */
  function usedPairs(source: Source): Pair[] {
    return Object.values(host.data().faders)
      .filter((fader) => fader.group === group.id && fader.id !== own)
      .flatMap((fader) => fader.routes.filter((route) => route.source === source.id))
      .flatMap(({ channels }) => (channels.length > 0 ? channels : allPairs(channelsOf(source), targets)))
  }

  /** 還可以用的聲道；全部都有推桿時是 null。 */
  const freePairs = (source: Source) => defaultPairs(channelsOf(source), targets, usedPairs(source))

  const isPicked = (source: Source) => source.id === route?.source
  const isBlocked = (source: Source) => !isPicked(source) && freePairs(source) === null

  function toggle(source: Source) {
    const channels = isPicked(source) ? null : freePairs(source)
    onchange(channels && { source: source.id, channels })
  }

  /** 一個聲道都沒選，等於不選這個來源。 */
  const connect = (source: Source, channels: Pair[]) =>
    onchange(channels.length > 0 ? { source: source.id, channels } : null)

  const toggleChannel = (source: Source, pair: Pair) =>
    connect(source, togglePair(chosen, pair, allPairs(channelsOf(source), targets)))

  /** 用一支推桿調整這個來源的全部聲道；聲道不多時沒有這個選擇。 */
  const surround = $derived.by(() => {
    if (!picked) return null
    const pairs = directPairs(channelsOf(picked), targets)
    if (!pairs) return null
    return {
      pairs,
      checked: samePairs(chosen, pairs),
      isUsed: overlap(usedPairs(picked), pairs),
      label: t('allChannels', { source: host.say(picked.name), channels: channelSuffix(channelsOf(picked), pairs)! }),
    }
  })

  /** 詢問軟體有沒有這條路由；選得很快時只採用最後一次的結果。 */
  $effect(() => {
    let current = true
    exists = undefined
    if (!route) return
    const { source, channels } = route
    host.request('route.probe', { routes: [{ group: group.id, source, channels }] }).then(
      ({ results }) => {
        if (current) exists = results[0].exists
      },
      (error) => console.warn('無法查詢路由', error),
    )
    return () => (current = false)
  })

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
  {#each sources as source (source.id)}
    <button type="button" aria-pressed={isPicked(source)} disabled={isBlocked(source)} onclick={() => toggle(source)}>
      {host.say(source.name)}
      <span class="meter">
        {#if source.meters > 0}<Meter id={source.id} />{/if}
      </span>
      <small>{isBlocked(source) ? t('hasFader') : '\u00a0'}</small>
    </button>
  {/each}
</div>

{#if picked}
  <div class="summary">
    {t('routeSummary', { source: host.say(picked.name), group: host.groupName(group) })}
    {#if exists === false}<small class="new">{t('newRouteHint')}</small>{/if}
    {#if exists === null}<small class="new">{t('unknownRouteHint')}</small>{/if}
  </div>
  {#if surround}
    <label class="all">
      <input
        type="checkbox"
        checked={surround.checked}
        disabled={surround.isUsed}
        onchange={() => connect(picked, surround.checked ? freePairs(picked)! : surround.pairs)}
      />
      <span>{surround.label}{#if surround.isUsed}<small>{t('hasFader')}</small>{/if}</span>
    </label>
  {/if}
  <button type="button" class="more" aria-expanded={advanced} onclick={() => (advanced = !advanced)}>
    {t('advancedChannels')}
  </button>
  {#if advanced}
    <table>
      <thead>
        <tr>
          <td></td>
          {#each group.channels as target (target.id)}<th scope="col">{host.say(target.name)}</th>{/each}
        </tr>
      </thead>
      <tbody>
        {#each picked.channels as channel (channel.id)}
          <tr>
            <th scope="row">{host.say(picked.name)} {host.say(channel.name)}</th>
            {#each group.channels as target (target.id)}
              <td>
                <input
                  type="checkbox"
                  aria-label="{host.say(picked.name)} {host.say(channel.name)} → {host.say(target.name)}"
                  checked={overlap(chosen, [{ from: channel.id, to: target.id }])}
                  disabled={overlap(usedPairs(picked), [{ from: channel.id, to: target.id }])}
                  onchange={() => toggleChannel(picked, { from: channel.id, to: target.id })}
                />
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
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

  .all {
    display: flex;
    align-items: start;
    gap: 8px;
    margin-top: 10px;
  }

  .new {
    color: #ffd08a;
  }

  .more {
    margin-top: 12px;
  }

  table {
    margin-top: 6px;
    border-collapse: collapse;
    font-size: 12px;
  }

  th {
    padding: 2px 10px 2px 0;
    color: var(--dim);
    font-weight: 400;
    text-align: left;
  }

  input {
    flex: none;
    width: 16px;
    height: 16px;
    min-height: 0;
    accent-color: var(--live);
  }
</style>

<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import { MASTERS, type Fader, type Group, type Target } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import { canControl, parseTarget, targetKey } from '../../state/pad-rules.ts'

  interface Props {
    editor: Editor
    label: string
    type: 'mute' | 'volume' | 'adjust'
    target: Target
    broken: boolean
    onchange: (target: Target) => void
  }

  let { editor, label, type, target, broken, onchange }: Props = $props()

  const { host } = $derived(editor)
  const SEVERAL = 'several'

  /** 選了「多支推桿」但還只勾一支。 */
  let choosing = $state(false)

  const ids = $derived('faders' in target ? target.faders : [])
  const several = $derived(ids.length > 1 || (choosing && 'faders' in target))
  const key = $derived(several ? SEVERAL : targetKey(target))

  const isShown = (fader: Fader | undefined): fader is Fader =>
    fader !== undefined && canControl(fader, type) && (fader.listed || ids.includes(fader.id))

  /** 已經選取但目前沒列出的也要留著，例如沒在執行的程式，否則看不出選了誰。 */
  const groups = $derived.by(() => {
    const data = host.data()
    const order = [...data.groupOrder, ...Object.keys(data.groups).filter((id) => !data.groupOrder.includes(id))]
    return order
      .map((id) => data.groups[id])
      .map((group) => ({
        group,
        faders: [...new Set([...group.faders, ...ids.filter((id) => data.faders[id]?.group === group.id)])]
          .map((id) => data.faders[id])
          .filter(isShown),
      }))
      .filter(({ faders }) => faders.length > 0)
  })

  /** 每一種來源，一次控制它在所有輸出上的推桿。 */
  const kinds = $derived.by(() => {
    const { faders, sources } = host.data()
    const found = new Map<string, string>()
    // 可以接到輸出的來源，名稱不帶聲道
    const names = new Map(sources.map(({ id, name }) => [id, host.say(name)]))
    for (const fader of Object.values(faders)) {
      if (fader.master || !canControl(fader, type)) continue
      for (const kind of fader.kinds) found.set(kind, names.get(kind) ?? host.channelName({ ...fader, name: null }))
    }
    return [...found].map(([id, name]) => ({ key: `kind:${id}`, name }))
  })
  /** 目前選的在清單裡；來源可能暫時沒有任何推桿。 */
  const isListed = $derived(several || key === `kind:${MASTERS}` || ids.length === 1 || kinds.some((kind) => kind.key === key))

  const nameOf = (fader: Fader, group: Group) =>
    t('name.fader', { fader: host.channelName(fader), group: host.groupName(group) })

  function choose(next: string) {
    choosing = next === SEVERAL
    if (choosing) {
      if (!('faders' in target)) onchange({ faders: [groups[0].faders[0].id] })
      return
    }
    const parsed = parseTarget(next)
    if (parsed) onchange(parsed)
  }

  function toggle(id: string) {
    const next = ids.includes(id) ? ids.filter((other) => other !== id) : [...ids, id]
    if (next.length > 0) onchange({ faders: next })
  }
</script>

<select class={{ broken }} aria-label={label} value={key} onchange={(event) => choose(event.currentTarget.value)}>
  {#if key === ''}<option value="" disabled>{t('pickTarget')}</option>
  {:else if (broken || !isListed) && !several}<option value={key}>{t('target.missing')}</option>{/if}
  <optgroup label={t('targetGroups')}>
    {#each kinds as { key: id, name } (id)}<option value={id}>{t('target.source', { source: name })}</option>{/each}
    <option value="kind:{MASTERS}">{t('target.masters')}</option>
    <option value={SEVERAL}>{t('targetSeveral')}</option>
  </optgroup>
  {#each groups as { group, faders } (group.id)}
    <optgroup label={host.groupName(group)}>
      {#each faders as fader (fader.id)}<option value="fader:{fader.id}">{nameOf(fader, group)}</option>{/each}
    </optgroup>
  {/each}
</select>
{#if several}
  <div class="list scroll" role="group" aria-label={t('targetSeveral')}>
    {#each groups as { group, faders } (group.id)}
      <b>{host.groupName(group)}</b>
      {#each faders as fader (fader.id)}
        <label>
          <input type="checkbox" checked={ids.includes(fader.id)} onchange={() => toggle(fader.id)} />
          {host.channelName(fader)}
        </label>
      {/each}
    {/each}
  </div>
{/if}

<style>
  select {
    width: 100%;
  }

  .broken {
    border-color: #ffb454;
  }

  .list {
    display: grid;
    gap: 2px;
    max-height: 180px;
    padding: 4px 8px;
    border: 1px solid var(--line);
    border-radius: 6px;
    overflow: auto;
  }

  b {
    margin-top: 4px;
    color: var(--dim);
    font-size: 12px;
    font-weight: 400;
  }

  label {
    display: flex;
    align-items: center;
    gap: 7px;
    min-height: 26px;
  }

  input {
    flex: none;
    width: 16px;
    height: 16px;
    min-height: 0;
    accent-color: var(--live);
  }
</style>

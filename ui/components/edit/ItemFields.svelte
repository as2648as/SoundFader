<!-- 調整的一項：對象，以及要變成什麼 -->
<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import { MASTERS, type Change, type Fader, type Item, type Target } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import { fadersOf, kindOf, LEVEL_RANGE, parseTarget, retarget, targetKey, usableItems } from '../../state/pad-rules.ts'
  import NumberInput from '../base/NumberInput.svelte'
  import Segmented from '../base/Segmented.svelte'

  interface Props {
    editor: Editor
    item: Item
    /** 找不到對象，例如推桿被刪除。 */
    bad: boolean
    onchange: (item: Item) => void
  }

  let { editor, item, bad, onchange }: Props = $props()

  const FIRST_CHANGE = -6

  const { host } = $derived(editor)
  const data = $derived(host.data())
  const { padTexts } = $derived(host)
  const plugins = $derived(Object.values(data.plugins))

  // ---- 推桿 ----

  const level = $derived('option' in item || 'switch' in item ? null : item)
  const aimed = $derived(level ? fadersOf(level, data.faders) : [])
  const hasVolume = $derived(aimed.length === 0 || aimed.some(({ range }) => range !== null))
  const hasMute = $derived(aimed.length === 0 || aimed.some(({ mute }) => mute !== null))

  const isListed = (fader: Fader | undefined): fader is Fader =>
    fader !== undefined && fader.listed && (fader.mute !== null || fader.range !== null)

  const kinds = $derived([
    ...new Set([...Object.values(data.faders).filter(isListed).map(kindOf).filter((kind) => kind !== null && kind !== MASTERS), MASTERS]),
  ] as string[])
  const groups = $derived.by(() => {
    const order = [...data.groupOrder, ...Object.keys(data.groups).filter((id) => !data.groupOrder.includes(id))]
    return order
      .map((id) => ({ group: data.groups[id], faders: data.groups[id].faders.map((fader) => data.faders[fader]).filter(isListed) }))
      .filter(({ faders }) => faders.length > 0)
  })
  const key = $derived(level ? targetKey(level) : '')
  const targets = $derived<Target[]>([
    ...kinds.map((kind) => ({ kind })),
    ...groups.flatMap(({ faders }) => faders.map(({ id }) => ({ faders: [id] }))),
  ])
  /** 目前的對象不在清單裡，例如好幾支推桿，或沒在執行的程式。 */
  const isOther = $derived(level !== null && !targets.some((target) => targetKey(target) === key))

  const volume = $derived(level?.db !== undefined ? 'db' : level?.by !== undefined ? 'by' : 'keep')
  const muted = $derived(level?.mute === undefined ? 'keep' : level.mute ? 'on' : 'off')

  function setVolume(how: 'keep' | 'db' | 'by') {
    if (!level || how === volume) return
    const { db: _, by: __, ...rest } = level
    const now = aimed.find(({ db }) => db !== null)?.db ?? 0
    onchange({ ...rest, ...(how === 'db' ? { db: now } : how === 'by' ? { by: FIRST_CHANGE } : {}) } as Target & Change)
  }

  function setMute(how: 'keep' | 'on' | 'off') {
    if (!level) return
    const { mute: _, ...rest } = level
    onchange({ ...rest, ...(how !== 'keep' && { mute: how === 'on' }) } as Target & Change)
  }

  // ---- 選項與開關 ----

  const option = $derived('option' in item ? data.options[item.option] : undefined)
  const providedBy = <T extends { plugin: string }>(items: Record<string, T>) =>
    plugins
      .map(({ id, name }) => ({ id, name: host.say(name), items: Object.values(items).filter(({ plugin }) => plugin === id) }))
      .filter((group) => group.items.length > 0)
</script>

<div class="fields">
  {#if level}
    <select class={{ bad }} aria-label={t('itemTarget')} value={key} onchange={(event) => onchange(retarget(level, parseTarget(event.currentTarget.value)))}>
      {#if isOther}<option value={key}>{padTexts.target(level)}</option>{/if}
      <optgroup label={t('allOutputs')}>
        {#each kinds as kind (kind)}<option value={targetKey({ kind })}>{padTexts.target({ kind })}</option>{/each}
      </optgroup>
      {#each groups as { group, faders } (group.id)}
        <optgroup label={host.groupName(group)}>
          {#each faders as fader (fader.id)}<option value={targetKey({ faders: [fader.id] })}>{padTexts.fader(fader)}</option>{/each}
        </optgroup>
      {/each}
    </select>
    <span>{t('volume')}</span>
    <!-- 至少要改變一樣，所以另一個不變時不能選不變 -->
    <Segmented
      stretch
      label={t('volume')}
      options={[
        { value: 'keep', label: t('keepValue'), disabled: muted === 'keep' },
        { value: 'db', label: t('volumeSet'), disabled: !hasVolume },
        { value: 'by', label: t('volumeChange'), disabled: !hasVolume },
      ]}
      value={volume}
      onchange={setVolume}
    />
    {#if volume !== 'keep'}
      {const [min, max] = $derived(LEVEL_RANGE[volume])}
      <div class="level">
        {#key volume}
          <NumberInput
            label={t('volume')}
            value={volume === 'by' ? level.by! : level.db === '-inf' ? min : level.db!}
            {min}
            {max}
            step={0.5}
            onchange={(value) => onchange({ ...level, ...(volume === 'by' ? { by: value } : { db: value <= min ? '-inf' : value }) })}
          />
        {/key} dB
      </div>
    {/if}
    <span>{t('mute')}</span>
    <Segmented
      stretch
      label={t('mute')}
      options={[
        { value: 'keep', label: t('keepValue'), disabled: volume === 'keep' },
        { value: 'on', label: t('mute'), disabled: !hasMute },
        { value: 'off', label: t('unmute'), disabled: !hasMute },
      ]}
      value={muted}
      onchange={setMute}
    />
  {:else if 'option' in item}
    <select
      class={{ bad: !option }}
      aria-label={t('itemTarget')}
      value={item.option}
      onchange={(event) => {
        const next = data.options[event.currentTarget.value]
        onchange({ option: next.id, item: next.value ?? usableItems(next)[0].id })
      }}
    >
      {#if !option}<option value={item.option}>{t('target.missing')}</option>{/if}
      {#each providedBy(data.options) as { id, name, items } (id)}
        <optgroup label={name}>
          {#each items.filter((one) => usableItems(one).length > 0) as one (one.id)}<option value={one.id}>{padTexts.option(one)}</option>{/each}
        </optgroup>
      {/each}
    </select>
    <select
      class={{ bad }}
      aria-label={t('itemOption')}
      value={item.item}
      onchange={(event) => onchange({ ...item, item: event.currentTarget.value })}
    >
      {#if bad}<option value={item.item}>{t('target.missing')}</option>{/if}
      {#each option?.items ?? [] as { id, name, hidden } (id)}
        <option value={id}>{hidden ? t('hiddenName', { name: host.say(name) }) : host.say(name)}</option>
      {/each}
    </select>
  {:else if 'switch' in item}
    <select
      class={{ bad }}
      aria-label={t('itemTarget')}
      value={item.switch}
      onchange={(event) => onchange({ ...item, switch: event.currentTarget.value })}
    >
      {#if bad}<option value={item.switch}>{t('target.missing')}</option>{/if}
      {#each providedBy(data.switches) as { id, name, items } (id)}
        <optgroup label={name}>
          {#each items as one (one.id)}<option value={one.id}>{host.say(one.name)}</option>{/each}
        </optgroup>
      {/each}
    </select>
    <Segmented
      stretch
      label={padTexts.itemName(item)}
      options={[
        { value: 'on', label: t('switchOn') },
        { value: 'off', label: t('switchOff') },
      ]}
      value={item.on ? 'on' : 'off'}
      onchange={(value) => onchange({ ...item, on: value === 'on' })}
    />
  {/if}
</div>

<style>
  .fields {
    display: grid;
    flex: 1 0 100%;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
    min-width: 0;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 7px;
  }

  select {
    width: 100%;
  }

  .bad {
    border-color: #ffb454;
  }

  span {
    margin-top: 4px;
    color: var(--dim);
  }

  .level {
    display: flex;
    align-items: center;
    gap: 6px;
  }
</style>

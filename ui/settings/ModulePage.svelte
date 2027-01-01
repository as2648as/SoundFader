<!-- 從插件提供的幾種裡選一種並改它的選項；排法與樣式共用 -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import { locale, t } from '../i18n/index.svelte.ts'
  import type { Option, OptionValue, Text } from '../layout-plugins/api.ts'
  import { optionsOf, textOf, type Measured } from '../layout/arranging.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { SettingIcon } from './parts/icons.ts'
  import Card from './parts/Card.svelte'
  import Fields from './parts/Fields.svelte'
  import Section from './parts/Section.svelte'
  import Tiles from './parts/Tiles.svelte'
  import Wide from './parts/Wide.svelte'
  import Problem from './Problem.svelte'

  interface Module {
    id: string
    name: Text
    /** 34 x 22 的 SVG path。 */
    icon?: string
    options?: Option[]
  }

  interface Props {
    panel: Panel
    ability: 'layouts' | 'styles'
    title: string
    icon: SettingIcon
    modules: readonly Module[]
    /** 目前使用的，不一定在 `modules` 裡。 */
    current: Module
    note?: string
    /** 要列出的選項。 */
    fields: readonly Option[]
    values: Readonly<Record<string, OptionValue>>
    /** 名稱下方的標示。 */
    tagOf?: (module: Module) => string | undefined
    measured?: Measured
    onchoose: (id: string) => void
    onpreview: (id: string, value: OptionValue) => void
    onoption: (id: string, value: OptionValue) => void
    onreset: () => void
    /** 選項與還原之間的卡片。 */
    children?: Snippet
  }

  let {
    panel,
    ability,
    title,
    icon,
    modules,
    current,
    note,
    fields,
    values,
    tagOf,
    measured,
    onchoose,
    onpreview,
    onoption,
    onreset,
    children,
  }: Props = $props()

  /** 沒有寫圖示時畫三個方塊。 */
  const USUAL_ICON = 'M4 5h6v12H4zM14 5h6v12h-6zM24 5h6v12h-6z'

  const nameOf = ({ name }: Module) => textOf(name, locale.current)
  /** 外部的寫出插件名稱。 */
  const sourceOf = ({ id }: Module) => {
    const plugin = panel.plugins.find((plugin) => id.startsWith(`${plugin.id}/`))
    return plugin && !plugin.builtin ? panel.say(plugin.name) : undefined
  }
  const isListed = $derived(modules.some(({ id }) => id === current.id))
  const isUsual = $derived.by(() => {
    const usual = optionsOf(current)
    return Object.keys(usual).every((id) => values[id] === usual[id])
  })
</script>

{#snippet picture(id: string)}
  <svg width="44" height="28" viewBox="0 0 34 22" aria-hidden="true"><path d={modules.find((module) => module.id === id)?.icon ?? USUAL_ICON} /></svg>
{/snippet}

<Section>
  {#each panel.plugins as plugin (plugin.id)}<Problem {panel} {plugin} {ability} />{/each}
  <Card {icon} {title} {note}>
    {#if modules.length > 0}
      <Wide>
        <Tiles
          label={title}
          options={modules.map((module) => ({
            value: module.id,
            label: nameOf(module),
            notes: [sourceOf(module), tagOf?.(module)].filter((note) => note !== undefined),
          }))}
          value={current.id}
          {picture}
          onchange={onchoose}
        />
      </Wide>
    {/if}
    {#if isListed}
      {#key current.id}<Fields {fields} {values} say={panel.say} {measured} {onpreview} onchange={onoption} />{/key}
    {/if}
  </Card>
  {@render children?.()}
  {#if isListed && current.options?.length}
    <Card icon="restart" title={t('startOver')} note={t('startOverNote', { name: nameOf(current) })} disabled={isUsual}>
      {#snippet control()}<button type="button" onclick={onreset}>{t('reset')}</button>{/snippet}
    </Card>
  {/if}
</Section>

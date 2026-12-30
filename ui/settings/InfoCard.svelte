<!-- 插件列出的一段資訊；收合時看得到摘要 -->
<script lang="ts">
  import type { InfoSection, Say } from '../state/api.ts'
  import Card from './parts/Card.svelte'
  import type { SettingIcon } from './parts/icons.ts'
  import Row from './parts/Row.svelte'
  import Wide from './parts/Wide.svelte'

  interface Props {
    icon: SettingIcon
    title: string
    summary: string
    sections: readonly InfoSection[]
    say: (say: Say) => string
  }

  let { icon, title, summary, sections, say }: Props = $props()

  const maybe = (text: Say | null) => (text === null ? undefined : say(text))
</script>

<Card {icon} {title} {summary}>
  {#each sections as { rows, note }, index (index)}
    {#each rows as { name, note, value, detail }, index (index)}
      <Row title={say(name)} note={maybe(note)}>
        <span class="value">{say(value)}{#if detail}<small>{say(detail)}</small>{/if}</span>
      </Row>
    {/each}
    {#if note}<Wide><small>{say(note)}</small></Wide>{/if}
  {/each}
</Card>

<style>
  .value {
    text-align: right;
    overflow-wrap: anywhere;
  }

  small {
    display: block;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }
</style>

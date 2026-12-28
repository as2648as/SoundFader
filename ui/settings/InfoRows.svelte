<script lang="ts">
  import Field from '../components/base/Field.svelte'
  import type { InfoSection, Say } from '../state/api.ts'

  let { section, say }: { section: InfoSection; say: (say: Say) => string } = $props()

  const maybe = (text: Say | null) => (text === null ? undefined : say(text))
</script>

{#each section.rows as { name, note, value, detail }, index (index)}
  <Field label={say(name)} note={maybe(note)} group>
    <span class="value">{say(value)}{#if detail}<small>{say(detail)}</small>{/if}</span>
  </Field>
{/each}
{#if section.note}<small class="note">{say(section.note)}</small>{/if}

<style>
  .value {
    display: block;
    text-align: right;
    overflow-wrap: anywhere;
  }

  small {
    display: block;
    font-size: 12px;
    line-height: 18px;
  }
</style>

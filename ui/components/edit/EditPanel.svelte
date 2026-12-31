<script lang="ts">
  import { tick } from 'svelte'
  import { t } from '../../i18n/index.svelte.ts'
  import type { Editor, Selection } from '../../state/editor.svelte.ts'
  import { groupOf } from '../../state/master.ts'
  import DeletedPanel from './DeletedPanel.svelte'
  import FaderPanel from './FaderPanel.svelte'
  import GroupPanel from './GroupPanel.svelte'
  import Inspector from './Inspector.svelte'
  import NewFaderPanel from './NewFaderPanel.svelte'
  import NewPadPanel from './NewPadPanel.svelte'
  import { padElement } from './pad-measure.ts'
  import PadPanel from './PadPanel.svelte'

  let { editor, selection, width = $bindable() }: { editor: Editor; selection: Selection; width: number } = $props()

  const { host } = $derived(editor)
  const group = $derived(selection.kind === 'channel' ? groupOf(host.data(), selection.id) : undefined)
  const fader = $derived(selection.kind === 'channel' && !group ? host.data().faders[selection.id] : undefined)

  const title = $derived.by(() => {
    switch (selection.kind) {
      case 'channel':
        return host.groupName(group ?? host.data().groups[fader!.group])
      case 'newFader':
        return t('addFader')
      case 'pad':
        return t('padSettings')
      case 'newPad':
        return t('addPad')
      case 'deleted':
        return t(selection.what === 'pad' ? 'deletedPad' : 'deletedFader')
    }
  })

  /** 側欄開啟後主畫面變小，選取的推桿可能被擠到看不見的地方。 */
  function keepVisible() {
    const find = {
      channel: (id: string) => document.querySelector(`[data-channel=${CSS.escape(id)}]`),
      pad: padElement,
    }
    if (selection.kind !== 'channel' && selection.kind !== 'pad') return
    const { kind, id } = selection
    void tick().then(() => find[kind](id)?.scrollIntoView({ block: 'nearest', inline: 'nearest' }))
  }
</script>

<Inspector {title} failure={editor.failure} onclose={() => editor.select(null)} bind:width>
  {#key selection}
    <div {@attach keepVisible}>
      {#if group}
        <GroupPanel {editor} {group} />
      {:else if fader}
        <FaderPanel {editor} {fader} />
      {:else if selection.kind === 'newFader'}
        <NewFaderPanel {editor} />
      {:else if selection.kind === 'pad'}
        <PadPanel {editor} pad={host.data().pads[selection.id]} />
      {:else if selection.kind === 'newPad'}
        <NewPadPanel {editor} x={selection.x} y={selection.y} />
      {:else if selection.kind === 'deleted'}
        <DeletedPanel {editor} deleted={selection} />
      {/if}
    </div>
  {/key}
</Inspector>

<style>
  div :global(.tiles) {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;

    :global(button) {
      min-width: 0;
      padding: 6px 8px;
      text-align: center;
    }

    :global(button[aria-pressed='true']) {
      border-color: var(--live);
      box-shadow: inset 0 0 0 1px var(--live);
    }
  }
</style>

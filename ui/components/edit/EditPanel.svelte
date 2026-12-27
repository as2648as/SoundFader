<script lang="ts">
  import { tick } from 'svelte'
  import { t } from '../../i18n/index.svelte.ts'
  import type { Editor, Selection } from '../../state/editor.svelte.ts'
  import DeletedPanel from './DeletedPanel.svelte'
  import FaderPanel from './FaderPanel.svelte'
  import GroupPanel from './GroupPanel.svelte'
  import Inspector from './Inspector.svelte'
  import NewFaderPanel from './NewFaderPanel.svelte'

  let { editor, selection }: { editor: Editor; selection: Selection } = $props()

  const { host } = $derived(editor)
  const group = $derived(selection.kind === 'channel' ? host.data().groups[selection.id] : undefined)
  const fader = $derived(selection.kind === 'channel' && !group ? host.data().faders[selection.id] : undefined)

  const title = $derived.by(() => {
    switch (selection.kind) {
      case 'channel':
        return host.groupName(group ?? host.data().groups[fader!.group])
      case 'newFader':
        return t('addFader')
      case 'deleted':
        return t('deletedFader')
    }
  })

  /** 側欄開啟後主畫面變小，選取的推桿可能被擠到看不見的地方。 */
  function keepVisible() {
    if (selection.kind !== 'channel') return
    const id = CSS.escape(selection.id)
    void tick().then(() =>
      document.querySelector(`[data-channel=${id}]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' }),
    )
  }
</script>

<Inspector {title} failure={editor.failure} onclose={() => editor.select(null)}>
  {#key selection}
    <div {@attach keepVisible}>
      {#if group}
        <GroupPanel {editor} {group} />
      {:else if fader}
        <FaderPanel {editor} {fader} />
      {:else if selection.kind === 'newFader'}
        <NewFaderPanel {editor} />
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

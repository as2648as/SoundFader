<!-- 輸出的標題，或只有裝置標籤與選項。編輯版面時，隱藏的輸出可以在這裡恢復顯示 -->
<script lang="ts">
  import { splitFaders } from '../../../layout/group-faders.ts'
  import type { TitlePart } from '../../../layout-plugins/view.ts'
  import HiddenGroup from '../../edit/HiddenGroup.svelte'
  import GroupOptions from '../../GroupOptions.svelte'
  import GroupTitle from '../../GroupTitle.svelte'
  import type { PartProps } from '../parts.svelte.ts'

  let { ui, part }: PartProps<TitlePart> = $props()

  const { panel, popups } = $derived(ui)
  const group = $derived(panel.groups.find(({ id }) => id === part.id))
  const onmenu = (x: number, y: number, option: string) => popups.openChannelMenu(part.id, x, y, option)
</script>

{#if group}
  {#if group.hidden}<HiddenGroup onshow={() => void panel.editor.setHidden(group.id, false)} />{/if}
  {#if part.only === 'options'}
    <div class="options-only"><GroupOptions {group} {onmenu} /></div>
  {:else}
    <GroupTitle
      {group}
      concealed={splitFaders(group).concealed}
      soloButton={panel.settings.soloButton}
      {onmenu}
      ontoggle={() => panel.toggleFolded(group.id)}
    />
  {/if}
{/if}

<style>
  /* 和其他內容的間距由插件決定 */
  .options-only {
    --options-margin: 0;
  }
</style>

<script lang="ts">
  import { fromAction } from 'svelte/attachments'
  import type { ViewProps } from '../../../ui/layout-plugins/view.ts'
  import { say, TEXTS } from '../shared/texts.ts'
  import Output from './Output.svelte'
  import { foldedOf, mainChoices, outputsOf, toggled } from './shown.ts'

  let { host }: ViewProps = $props()

  const outputs = $derived(outputsOf(host))
  const folded = $derived(foldedOf(host.data))
  const choices = $derived(mainChoices(host))

  const save = (folded: string[]) => host.save({ version: 1, folded })

  /** 沒有在播放的程式不在這裡，主程式會改用看得到它的排法。 */
  export function reveal(id: string): boolean {
    const output = outputs.find(({ group, playing }) => group.master === id || playing.some((fader) => fader.id === id))
    if (!output) return false
    if (id !== output.group.master && folded.includes(output.group.id)) save(toggled(folded, output.group.id))
    return true
  }
</script>

<div class="outputs" {@attach fromAction(host.parts.scroll, () => ({}))}>
  {#each outputs as { group, playing } (group.id)}
    <Output
      {host}
      {group}
      {playing}
      choices={group.id === host.main?.group ? choices : null}
      isFolded={folded.includes(group.id)}
      onfold={() => save(toggled(folded, group.id))}
    />
  {/each}
  {#if outputs.every(({ playing }) => playing.length === 0)}
    <p>{say(host.groups.length === 0 ? TEXTS.allHidden : TEXTS.nothingPlaying, host.language)}</p>
  {/if}
</div>

<style>
  /* 捲軸的位置固定保留，推桿與按鈕才不會在展開與收合時左右移動。
     捲軸佔 10px，加上右邊的 4px 和左邊的空白一樣寬，捲軸也不會貼著內容 */
  .outputs {
    /* 每一列的名稱一樣寬，推桿才會上下對齊 */
    --title-column: 88px;

    flex: 0 1 auto;
    padding: 10px 4px 10px 14px;
    overflow: hidden auto;
    scrollbar-gutter: stable;
  }

  p {
    margin: 0;
    padding: 20px 8px;
    color: var(--dim);
    text-align: center;
  }
</style>

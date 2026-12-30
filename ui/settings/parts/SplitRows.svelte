<!-- 把一排編號切成幾段：每一段是一列，選它有幾個；沒有指定的由插件判斷 -->
<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import { fix, partsOf, release, type Part } from '../../layout/split.ts'
  import Pick from './Pick.svelte'
  import Row from './Row.svelte'

  interface Props {
    /** 裝置的名稱。 */
    label: string
    /** 接在編號前面，例如「輸入」。 */
    note: string
    size: number
    auto: string | null
    value: string
    onchange: (value: string) => void
  }

  let { label, note, size, auto, value, onchange }: Props = $props()

  const WIDTHS = [1, 2, 4, 8]
  const AUTO = 'auto'

  const parts = $derived(partsOf(size, auto, value))
  const widthOf = ({ first, last }: Part) => last - first + 1
  const nameOf = (width: number) => (width === 1 ? t('mono') : width === 2 ? t('stereo') : t('manyChannels', { count: width }))
  const placeOf = ({ first, last }: Part) => `${note} ${first === last ? first : `${first}-${last}`}`.trim()

  /** 目前的寬度一定選得到；放不進剩下的編號的不能選。 */
  const optionsFor = (part: Part) => {
    const now = widthOf(part)
    const widths = [...new Set([...WIDTHS, now])].sort((a, b) => a - b)
    return [
      { value: AUTO, label: part.by === 'user' ? t('splitAuto') : t('splitAutoAs', { name: part.by === 'unused' ? t('splitUnused') : nameOf(now) }) },
      ...widths.map((width) => ({ value: String(width), label: nameOf(width), disabled: part.first + width - 1 > size })),
    ]
  }

  const choose = (part: Part, width: string) =>
    onchange(width === AUTO ? release(value, part.first) : fix(value, [{ first: part.first, last: part.first + Number(width) - 1 }]))
</script>

{#each parts as part (part.first)}
  <Row title={label} note={placeOf(part)}>
    <Pick
      list
      label="{label} {placeOf(part)}"
      options={optionsFor(part)}
      value={part.by === 'user' ? String(widthOf(part)) : AUTO}
      onchange={(width) => choose(part, width)}
    />
  </Row>
{/each}

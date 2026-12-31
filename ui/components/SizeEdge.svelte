<!-- 主畫面裡可以調整大小的邊線；大小存在設定裡 -->
<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import Edge from '../layout-plugins/kit/Edge.svelte'
  import { SIZES, type SizeName } from '../layout/sizes.ts'
  import type { Panel } from '../state/panel.svelte.ts'

  interface Props {
    panel: Panel
    name: SizeName
    value: number
    grows: 'left' | 'up'
    scale?: number
    measure: () => number
  }

  let { panel, name, ...edge }: Props = $props()
</script>

<Edge
  {...edge}
  {...SIZES[name]}
  label={t(name === 'sidebar' ? 'resizeSidebar' : 'resizePads')}
  onpreview={(wanted) => panel.previewSize(name, wanted)}
  onchange={(value) => panel.resize(name, value)}
  onreset={() => panel.resize(name, null)}
/>

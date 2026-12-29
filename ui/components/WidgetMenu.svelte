<!-- 選擇狀態列要顯示哪些小工具 -->
<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import { placeMenu } from '../layout/popup.ts'
  import type { WidgetView } from '../state/view.ts'
  import Menu from './base/Menu.svelte'
  import { keepPlaced } from './placed.ts'

  interface Props {
    widgets: readonly WidgetView[]
    /** 在哪裡按下右鍵。 */
    x: number
    onshow: (id: string, shown: boolean) => void
  }

  let { widgets, x, onshow }: Props = $props()

  /** 狀態列的高度，選單不蓋住它。 */
  const BAR = 29

  const items = $derived(
    widgets.map(({ id, name, source, shown }) => ({ id, label: name, note: source, kind: 'box' as const, checked: shown, enabled: true })),
  )
</script>

<div
  class="popup"
  data-popup
  {@attach (element) => keepPlaced(element, (menu, { width, height }) => placeMenu(x, height, menu, { width, height: height - BAR }))}
>
  <Menu
    label={t('shownInStatusBar')}
    sections={[{ heading: null, items }]}
    onchoose={(id) => onshow(id, !widgets.find((widget) => widget.id === id)!.shown)}
  >
    {#snippet header()}<div class="title">{t('shownInStatusBar')}</div>{/snippet}
  </Menu>
</div>

<style>
  .popup {
    position: absolute;
    display: flex;
    flex-direction: column;
    z-index: 18;
    width: max-content;
    min-width: 220px;
    max-width: min(360px, calc(100% - 16px));
    max-height: calc(100% - 90px);
  }

  /* 名稱與來源都可能很長 */
  .popup :global([role='menuitemcheckbox'] > small) {
    margin-left: auto;
    padding-left: 14px;
    text-align: right;
  }

  .title {
    padding: 5px 10px 4px;
    font-weight: 600;
  }
</style>

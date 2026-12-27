<script lang="ts">
  import { tick } from 'svelte'
  import { t } from '../../i18n/index.svelte.ts'
  import { DEFAULT_PAD_COLOR, isFree, padTextColor } from '../../layout/pads.ts'
  import type { Pad } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import ColorInput from '../base/ColorInput.svelte'
  import Field from '../base/Field.svelte'
  import Segmented from '../base/Segmented.svelte'
  import Stepper from '../base/Stepper.svelte'
  import { padElement, textFits } from './pad-measure.ts'
  import Section from './Section.svelte'

  let { editor, pad }: { editor: Editor; pad: Pad } = $props()

  const FONT = { min: 11, max: 28 }
  const MAX_ROWS = 4
  const DEFAULT_STYLE: Pad['style'] = {
    size: 14,
    bold: false,
    italic: false,
    align: 'center',
    color: null,
    background: null,
  }
  const ALIGN_PATHS = {
    left: 'M2 4h12M2 8h7M2 12h10',
    center: 'M2 4h12M4.5 8h7M3 12h10',
    right: 'M2 4h12M7 8h7M4 12h10',
  }

  const pads = $derived(Object.values(editor.host.data().pads))

  type Step = { size: number; w: number; h: number }
  /** 往這個方向再調一次放不放得下；要量測畫面上的按鈕才知道。 */
  let possible = $state.raw<Record<keyof Step, { less: boolean; more: boolean }> | null>(null)

  /** 畫面更新後才量得到新的大小。 */
  function measure() {
    const { id, x, y, w, h, style } = pad
    void [pad.text, style.bold, style.italic, pads]
    void tick().then(() => {
      const element = padElement(id)
      if (!element) return
      const fits = (change: Partial<Step>) => {
        const next = { w, h, size: style.size, ...change }
        const area = { x, y, w: next.w, h: next.h }
        // 只有變小或字變大時，文字才可能放不下
        const tighter = next.w < w || next.h < h || next.size > style.size
        return (
          isFree(area, pads, MAX_ROWS, [id]) &&
          (!tighter || textFits(element, { w: next.w, h: next.h, fontSize: next.size }))
        )
      }
      possible = {
        size: { less: style.size > FONT.min, more: style.size < FONT.max && fits({ size: style.size + 1 }) },
        w: { less: fits({ w: w - 1 }), more: fits({ w: w + 1 }) },
        h: { less: fits({ h: h - 1 }), more: fits({ h: h + 1 }) },
      }
    })
  }
  $effect(measure)

  const setStyle = (style: Partial<Pad['style']>) => void editor.updatePad(pad.id, { style })
</script>

{#snippet picture(align: Pad['style']['align'])}
  <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={ALIGN_PATHS[align]} /></svg>
{/snippet}

<div class="text">
  <Field label={t('fontSize')} group>
    <Stepper
      label={t('fontSize')}
      value={pad.style.size}
      canDecrease={possible?.size.less ?? false}
      canIncrease={possible?.size.more ?? false}
      onstep={(step) => setStyle({ size: pad.style.size + step })}
    />
  </Field>
  <div class="styles">
    <span class="emphasis">
      <button
        type="button"
        title={t('bold')}
        aria-label={t('bold')}
        aria-pressed={pad.style.bold}
        onclick={() => setStyle({ bold: !pad.style.bold })}><b>B</b></button
      >
      <button
        type="button"
        title={t('italic')}
        aria-label={t('italic')}
        aria-pressed={pad.style.italic}
        onclick={() => setStyle({ italic: !pad.style.italic })}><i>I</i></button
      >
    </span>
    <Segmented
      label={t('textAlign')}
      options={[
        { value: 'left', label: t('alignLeft') },
        { value: 'center', label: t('alignCenter') },
        { value: 'right', label: t('alignRight') },
      ]}
      value={pad.style.align}
      onchange={(align) => setStyle({ align })}
      icon={picture}
    />
  </div>
</div>
<Section title={t('colors')}>
  <Field label={t('textColor')}>
    <ColorInput
      label={t('textColor')}
      value={padTextColor(pad.style.color, pad.style.background)}
      oninput={(color) => setStyle({ color })}
    />
  </Field>
  <Field label={t('padColor')}>
    <ColorInput
      label={t('padColor')}
      value={pad.style.background ?? DEFAULT_PAD_COLOR}
      oninput={(background) => setStyle({ background })}
    />
  </Field>
</Section>
<Section title={t('padSize')}>
  <Field label={t('padWidth')} group>
    <Stepper
      label={t('padWidth')}
      value={pad.w}
      canDecrease={possible?.w.less ?? false}
      canIncrease={possible?.w.more ?? false}
      onstep={(step) => void editor.placePads([{ id: pad.id, x: pad.x, y: pad.y, w: pad.w + step, h: pad.h }])}
    />
  </Field>
  <Field label={t('padHeight')} group>
    <Stepper
      label={t('padHeight')}
      value={pad.h}
      canDecrease={possible?.h.less ?? false}
      canIncrease={possible?.h.more ?? false}
      onstep={(step) => void editor.placePads([{ id: pad.id, x: pad.x, y: pad.y, w: pad.w, h: pad.h + step }])}
    />
  </Field>
  <small>{t('padMoveHint')}</small>
</Section>
<button type="button" class="reset" onclick={() => setStyle(DEFAULT_STYLE)}>{t('resetStyle')}</button>

<style>
  .styles {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 44px;
  }

  .emphasis {
    display: inline-flex;
    border: 1px solid var(--line);
    border-radius: 7px;
    overflow: hidden;

    button {
      width: 34px;
      padding: 0;
      border: 0;
      border-radius: 0;
      background: none;
      color: var(--dim);

      &[aria-pressed='true'] {
        background: var(--raise);
        color: var(--text);
      }
    }
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }

  .reset {
    margin-top: 26px;
  }
</style>

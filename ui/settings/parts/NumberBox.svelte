<!-- 數字：滑桿加數字框；格數太多時滑桿移動一點就差太多，只留數字框 -->
<script lang="ts">
  import { NumberControl, type NumberSetting } from '../../components/base/number.svelte.ts'

  interface Props extends NumberSetting {
    label: string
    unit?: string
  }

  let { label, unit, ...setting }: Props = $props()

  const control = new NumberControl(() => setting)
  const { min, max, step = 1 } = $derived(setting)
</script>

{#if control.hasSlider}
  <!-- 範圍要寫在值前面，否則會先被預設的上限 100 截斷 -->
  <input type="range" aria-label={label} {min} {max} {step} value={control.value ?? min} oninput={control.slide} onchange={control.drop} {@attach control.wheel} />
{/if}
<span class="box">
  <input type="number" aria-label={label} {min} {max} {step} value={control.value ?? ''} onchange={(event) => control.type(event)} {@attach control.wheel} />
  {#if unit}<span>{unit}</span>{/if}
</span>

<style>
  input[type='range'] {
    flex: 0 1 auto;
    width: 160px;
    min-width: 80px;
    min-height: 24px;
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    accent-color: var(--live);
  }

  .box {
    position: relative;
    flex: none;

    span {
      position: absolute;
      top: 50%;
      right: 9px;
      font-size: 12px;
      pointer-events: none;
      translate: 0 -50%;
    }
  }

  input[type='number'] {
    width: 84px;
    min-height: 32px;
    padding-right: 10px;
    color: var(--text);
    text-align: right;
    appearance: textfield;
    user-select: text;

    &:has(+ span) {
      padding-right: 30px;
    }

    &::-webkit-inner-spin-button {
      display: none;
    }
  }
</style>

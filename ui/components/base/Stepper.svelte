<script lang="ts">
  interface Props {
    label: string
    value: number
    /** 不能再增加或減少時停用該按鈕；例如文字已經放不下。 */
    canDecrease: boolean
    canIncrease: boolean
    onstep: (direction: -1 | 1) => void
  }

  let { label, value, canDecrease, canIncrease, onstep }: Props = $props()
</script>

<span class="stepper" role="group" aria-label={label}>
  <button type="button" aria-label="{label} −" disabled={!canDecrease} onclick={() => onstep(-1)}>−</button>
  <b aria-live="polite">{value}</b>
  <button type="button" aria-label="{label} +" disabled={!canIncrease} onclick={() => onstep(1)}>+</button>
</span>

<style>
  .stepper {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  button {
    width: 32px;
    padding: 0;
  }

  b {
    min-width: 20px;
    color: var(--text);
    text-align: center;
  }
</style>

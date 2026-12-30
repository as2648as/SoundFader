<!-- 開關，左邊寫「開」或「關」 -->
<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'

  interface Props {
    label: string
    checked: boolean
    onchange: (checked: boolean) => void
    /** 要等別的事同意才改變：先恢復原狀，由 `checked` 決定。 */
    waits?: boolean
  }

  let { label, checked, onchange, waits = false }: Props = $props()
</script>

<label>
  <span aria-hidden="true">{t(checked ? 'on' : 'off')}</span>
  <input
    type="checkbox"
    role="switch"
    aria-label={label}
    {checked}
    onchange={(event) => {
      const on = event.currentTarget.checked
      if (waits) event.currentTarget.checked = checked
      onchange(on)
    }}
  />
</label>

<style>
  label {
    display: flex;
    align-items: center;
    gap: 12px;
    cursor: pointer;
  }

  input {
    position: relative;
    flex: none;
    width: 40px;
    height: 20px;
    min-height: 0;
    margin: 0;
    padding: 0;
    border: 1px solid #8a97ad;
    border-radius: 10px;
    background: none;
    appearance: none;
    cursor: pointer;

    &::after {
      content: '';
      position: absolute;
      top: 3px;
      left: 3px;
      width: 12px;
      height: 12px;
      border-radius: 50%;
      background: #c6cfdf;
      transition: translate 0.12s;
    }

    &:checked {
      border-color: var(--live);
      background: var(--live);

      &::after {
        background: var(--on-live);
        translate: 20px 0;
      }
    }
  }
</style>

<script lang="ts">
  interface Props {
    label: string
    /** #rrggbb */
    value: string
    oninput: (color: string) => void
  }

  let { label, value, oninput }: Props = $props()
</script>

<input type="color" {value} title={label} aria-label={label} oninput={(event) => oninput(event.currentTarget.value)} />

<style>
  input {
    flex: none;
    width: 36px;
    min-height: 30px;
    padding: 2px;
  }
</style>

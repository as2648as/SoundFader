<script lang="ts">
  interface Props {
    label: string
    value: string
    placeholder?: string
    maxlength?: number
    oninput: (text: string) => void
  }

  let { label, value, placeholder, maxlength = 40, oninput }: Props = $props()

  /** 輸入中的內容。核心會去掉前後的空白，直接顯示讀回的值會打斷輸入。 */
  let draft = $state<string | null>(null)
</script>

<input
  type="text"
  autocomplete="off"
  aria-label={label}
  value={draft ?? value}
  {placeholder}
  {maxlength}
  oninput={(event) => {
    draft = event.currentTarget.value
    oninput(draft)
  }}
  onkeydown={(event) => event.key === 'Enter' && !event.isComposing && event.currentTarget.blur()}
  onblur={() => (draft = null)}
/>

<style>
  input {
    flex: 1;
    width: 100%;
    min-width: 0;
    user-select: text;
  }
</style>

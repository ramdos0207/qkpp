<script lang="ts">
  interface Props {
    value: number
    change: (value: number) => void
    max?: number
  }

  let { value, change, max }: Props = $props()
</script>

<div class="penalty">
  <label class="field">
    誤宣言で引く枚数
    <select
      value={value === -1 ? 'same' : 'fixed'}
      onchange={(e) => change(e.currentTarget.value === 'same' ? -1 : 1)}
    >
      <option value="same">出した枚数と同じ</option>
      <option value="fixed">枚数を指定</option>
    </select>
  </label>
  {#if value !== -1}
    <input
      type="number"
      aria-label="誤宣言の指定枚数"
      min="0"
      {max}
      {value}
      onchange={(e) => {
        if (e.currentTarget.value === '') e.currentTarget.value = String(value)
        else change(e.currentTarget.valueAsNumber)
      }}
    />
  {/if}
</div>

<style>
  .penalty {
    display: flex;
    align-items: end;
    gap: 8px;
    flex-wrap: wrap;
  }
  .field {
    flex: 1 1 8.5rem;
  }
  input {
    flex: 1 1 4.5rem;
  }
</style>

<script lang="ts">
  interface Props {
    value: string
  }

  let { value = $bindable() }: Props = $props()
</script>

<label class="field">
  ファイル名
  <span>
    <input
      aria-label="ファイル名"
      placeholder="例　myRule"
      autocapitalize="off"
      spellcheck="false"
      {value}
      oninput={(e) => {
        const input = e.currentTarget
        value = input.value.replace(/\.ts$/i, '')
        input.value = value
      }}
    />
    <span aria-hidden="true">.ts</span>
  </span>
</label>

<style>
  :global(.row) > label {
    flex: 1 1 10rem;
  }
  label > span {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 8px;
    align-items: center;
  }
</style>

<script lang="ts">
  import { identifierError, controlError } from './identifier'

  interface Props {
    label: string
    value: string
    used: string[]
    change: (value: string) => void
    kind?: 'file' | 'control' | 'field'
  }

  let { label, value, used, change, kind = 'file' }: Props = $props()
  let error = $state('')
  $effect(() => {
    if (value) error = ''
  })
  function rename(input: HTMLInputElement) {
    const name = input.value
    if (name === value) return
    error =
      kind === 'file' ? identifierError(name, label) : controlError(name, label, kind === 'field')
    if (!error && used.includes(name))
      error = 'この' + label + 'は使用中です。別の名前を入力してください。'
    if (error) input.value = value
    else change(name)
  }
</script>

<label class="field">
  {label}
  <input
    {value}
    aria-label={label}
    autocapitalize="off"
    spellcheck="false"
    oninput={() => (error = '')}
    onchange={(e) => rename(e.currentTarget)}
  />
  {#if error}<small role="alert" class="error">{error}</small>{/if}
</label>

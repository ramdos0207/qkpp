<script lang="ts">
  import { X } from '@lucide/svelte'
  import { tick } from 'svelte'
  import { prefs } from '../app'
  import type { Active } from './api'
  import { readPlay, writeDeclarations, writePlay, type Declared, type Token } from './draft'
  import type { Selection } from './sequence'
  import JokerValues from './JokerValues.svelte'
  import NotationCards from './NotationCards.svelte'
  import TableLine from './TableLine.svelte'

  interface Props {
    room: Active
    hand: string[]
    indices: number[]
    preferred: number[]
    allowFactors: boolean
    symbolsOnly: boolean
    base: number
    handVersion: number
    accept: (selection: Selection) => void
  }

  let {
    room,
    hand,
    indices,
    preferred,
    allowFactors,
    symbolsOnly,
    base,
    handVersion,
    accept,
  }: Props = $props()

  let dialog = $state<HTMLDialogElement>()!
  let manualInput = $state<HTMLInputElement>()!
  let typing = $state(false)
  let written = $state('')
  let mistake = $state('')
  let numberInput = $state($prefs.notation === 'numbers')

  function inspectText(
    text: string,
    cards: string[],
    available: number[],
    allow: boolean,
    symbols: boolean,
    numbers: boolean,
  ) {
    try {
      return { selection: readPlay(text, cards, available, allow, symbols, numbers), error: '' }
    } catch (e) {
      return { selection: undefined, error: (e as Error).message }
    }
  }

  const available = $derived(
    typing ? [...indices, ...preferred.filter((i) => !indices.includes(i))] : [],
  )
  const parsed = $derived(
    typing
      ? inspectText(written, hand, available, allowFactors, symbolsOnly, numberInput)
      : undefined,
  )

  export async function open(tokens: Token[], declared: Declared) {
    const version = handVersion
    mistake = ''
    written = writePlay(tokens, hand, declared, symbolsOnly, false, numberInput)
    await tick()
    if (!dialog || version !== handVersion) return
    dialog.showModal()
    typing = true
    manualInput.focus()
    manualInput.select()
  }

  export function close() {
    written = ''
    dialog?.close()
  }

  function useNumbers(numbers: boolean) {
    const selected = parsed?.selection
    numberInput = numbers
    mistake = ''
    if (selected) {
      const suited = /[shdc♠♥♦♣]/i.test(written)
      written = writePlay(selected.tokens, hand, selected.declared, symbolsOnly, suited, numbers)
    }
  }

  function insertNotation(fragment: string) {
    const start = manualInput.selectionStart ?? written.length
    const end = manualInput.selectionEnd ?? start
    if (written.length - (end - start) + fragment.length > manualInput.maxLength) return
    manualInput.setRangeText(fragment, start, end, 'end')
    written = manualInput.value
    mistake = ''
    manualInput.focus()
  }

  function declareInText(next: Declared) {
    const current = parsed?.selection
    if (!current) return
    // Changing only the declarations keeps explicit suit marks, spaces and
    // superscript notation in the typed expression intact.
    const body = written
      .split(/[|｜]/, 1)[0]
      .trimEnd()
      .replace(/[#＃]$/, '')
    written = body + writeDeclarations(current.tokens, hand, next)
    mistake = ''
  }

  function parseNotation() {
    if (!parsed) return
    if (!parsed.selection) {
      mistake = parsed.error
      return
    }
    accept(parsed.selection)
    dialog.close()
  }
</script>

<dialog closedby="any" bind:this={dialog} aria-label="数譜入力" onclose={() => (typing = false)}>
  <form
    class="stack"
    onsubmit={(event) => {
      event.preventDefault()
      parseNotation()
    }}
  >
    <div class="spread">
      <h2>数譜入力</h2>
      <div class="row">
        <label class="check">
          <input
            type="checkbox"
            checked={numberInput}
            onchange={(e) => useNumbers(e.currentTarget.checked)}
          />数字で入力
        </label>
        <button type="button" class="icon" aria-label="閉じる" onclick={() => dialog.close()}>
          <X size={20} />
        </button>
      </div>
    </div>
    {#if typing}<TableLine {room} />{/if}
    <label class="field">
      札の並び
      <input
        bind:this={manualInput}
        bind:value={written}
        oninput={() => (mistake = '')}
        required
        maxlength="1024"
        placeholder={numberInput ? '12 13' : 'QK'}
        inputmode={numberInput ? 'numeric' : 'text'}
        autocomplete="off"
        autocapitalize="characters"
        spellcheck="false"
      />
    </label>
    {#if numberInput || allowFactors || (!symbolsOnly && hand.includes('X'))}
      <div class="symbols" role="group" aria-label="数譜の記号">
        {#if numberInput}
          <button type="button" onclick={() => insertNotation(' ')}>区切り</button>
        {/if}
        {#if allowFactors}
          <button type="button" aria-label="等号を挿入" onclick={() => insertNotation('=')}>
            =
          </button>
          <button type="button" aria-label="掛け算を挿入" onclick={() => insertNotation('*')}>
            ×
          </button>
          <button type="button" aria-label="指数記号を挿入" onclick={() => insertNotation('^')}>
            ^
          </button>
        {/if}
        {#if hand.includes('X')}
          {#if numberInput}
            <button type="button" aria-label="Xを挿入" onclick={() => insertNotation('X')}>
              X
            </button>
          {/if}
          {#if !symbolsOnly}
            <button type="button" aria-label="Xの宣言を挿入" onclick={() => insertNotation('|X=')}>
              |X=
            </button>
          {/if}
        {/if}
      </div>
    {/if}
    {#if parsed?.selection}
      {#key written}
        <NotationCards
          selection={parsed.selection}
          {hand}
          order={available}
          {symbolsOnly}
          numbers={numberInput}
          {base}
          replace={(text) => (written = text)}
        />
      {/key}
      {#if !symbolsOnly && parsed.selection.tokens.length > 1}
        <JokerValues
          {hand}
          tokens={parsed.selection.tokens}
          declared={parsed.selection.declared}
          change={declareInText}
        />
      {/if}
    {/if}
    {#if mistake}<p class="error" role="alert">{mistake}</p>{/if}
    <button class="primary">札を選択</button>
    {#if room.timer?.deadline}
      <small>入力中も時計は進みます。</small>
    {/if}
    <small class="muted">
      {#if numberInput}
        1〜13とXを空白かカンマで区切ります。<span class="num">12 13</span> はQとKの2枚です。
      {:else}
        A、2〜9、T、J、Q、K、Xを続けて入力します。1はA、0はTです。
      {/if}
      {#if allowFactors}合成数出しは <span class="num"> 6=2*3 </span>
        や <span class="num">8=2^3</span>（8=2³）と入力します。{/if}
      {#if !symbolsOnly && hand.includes('X')}Xの値はプレビューで選ぶか、 <span class="num">
          {numberInput ? 'X 3|X=2' : 'X3|X=2'}
        </span>
        のように追加できます。未定なら
        <span class="num">|X=?</span> と書けます。{/if}
    </small>
    <section>
      <h3>スートを指定する</h3>
      <small>
        <b class="num">{numberInput ? '12♠ 13♦' : 'Q♠K♦'}</b> や
        <b class="num">{numberInput ? '12s 13d' : 'QsKd'}</b>
        のように、各札の後に付けます。指定のない札は手札から自動で選びます。<br />
        <b class="num">s ♠　h ♥　d ♦　c ♣</b>
      </small>
      {#if parsed?.selection}
        {@const selected = parsed.selection}
        <div class="row">
          <button
            type="button"
            class="link"
            onclick={() =>
              (written = writePlay(
                selected.tokens,
                hand,
                selected.declared,
                symbolsOnly,
                true,
                numberInput,
              ))}
          >
            スートを補う
          </button>
          <button
            type="button"
            class="link"
            onclick={() =>
              (written = writePlay(
                selected.tokens,
                hand,
                selected.declared,
                symbolsOnly,
                false,
                numberInput,
              ))}
          >
            スートを省く
          </button>
        </div>
      {/if}
    </section>
  </form>
</dialog>

<style>
  form.stack {
    gap: 12px;
  }
  .symbols {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .symbols button {
    font-size: var(--sm);
    padding: 4px 8px;
    min-width: 40px;
  }
</style>

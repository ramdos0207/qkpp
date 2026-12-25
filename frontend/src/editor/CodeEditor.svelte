<script lang="ts">
  import {
    highlight,
    parseCode,
    signatures,
    signatureAt,
    type Language,
    type CommonFunction,
  } from './language'
  import { offsetAt, position, syntaxIssue, type Issue } from './diagnostics'

  interface Props {
    oninput?: () => void
    onblur?: () => void
    label: string
    language: Language
    value: string
    disabled?: boolean
    rows?: number
    common?: CommonFunction[]
    issues?: Issue[]
    file?: string
    openFile?: (issue: Issue) => void
  }

  let {
    oninput,
    onblur,
    label,
    language,
    value = $bindable(),
    disabled = false,
    rows = 0,
    common = [],
    issues = [],
    file = '',
    openFile,
  }: Props = $props()

  let wrapper = $state<HTMLDivElement>()!
  let input = $state<HTMLTextAreaElement>()!
  let cursor = $state(0)
  let focused = $state(false)
  let composing = $state(false)
  let left = $state(0),
    top = $state(0),
    height = $state(0),
    lineHeight = $state(0)
  let escapeTab = $state(false)
  let previous: string | undefined
  const source = $derived(value.replace(/\r\n?/g, '\n'))
  const tree = $derived(parseCode(source, language))
  const functions = $derived(signatures(source, tree, language, common))
  const here = $derived(position(source, cursor))
  // Keep the signature on blur. Collapsing a wrapped signature between
  // pointerdown and click would move the button the user is pressing.
  const help = $derived(!composing && !escapeTab && signatureAt(source, tree, functions, cursor))
  const local = $derived(language !== 'toml' && !composing && syntaxIssue(source, tree))
  const problems = $derived(issues.length ? issues : local ? [local] : [])
  const marked = $derived(problems.filter((p) => !p.file || p.file === file))

  function lineStarts(text: string) {
    const starts = [0]
    for (let i = text.indexOf('\n'); i >= 0; i = text.indexOf('\n', i + 1)) starts.push(i + 1)
    return starts
  }
  const starts = $derived(lineStarts(source))
  const first = $derived(lineHeight ? Math.max(0, Math.floor(top / lineHeight) - 1) : 0)
  const last = $derived(Math.min(starts.length, first + Math.ceil(height / (lineHeight || 1)) + 3))
  const shift = $derived(first * lineHeight - top)
  const markers = $derived(marked.map((p) => starts[p.line - 1] + p.column - 1))
  const tokens = $derived(
    highlight(source, tree, starts[first] ?? source.length, starts[last] ?? source.length, markers),
  )

  function sync() {
    top = input.scrollTop
    left = input.scrollLeft
    cursor = input.selectionDirection === 'backward' ? input.selectionStart : input.selectionEnd
  }
  // A native textarea puts the caret at the end on programmatic replacement.
  // Start a newly opened file at the top, but keep the selection during edits.
  $effect(() => {
    if (previous !== value && !hasFocus()) {
      input.setSelectionRange(0, 0)
      input.scrollTop = input.scrollLeft = 0
    }
    previous = value
    sync()
  })

  export function hasFocus() {
    return document.activeElement === input
  }

  export function focus(offset?: number) {
    if (offset !== undefined) input.setSelectionRange(offset, offset)
    input.focus()
    if (offset !== undefined) {
      const rowHeight = lineHeight || parseFloat(getComputedStyle(input).lineHeight)
      input.scrollTop = (position(input.value, offset).line - 3) * rowHeight
    }
    sync()
    wrapper.scrollIntoView({ block: 'nearest' })
  }
  function keydown(e: KeyboardEvent) {
    if (e.isComposing || e.key === 'Shift') return
    const leave = escapeTab
    escapeTab = e.key === 'Escape'
    if (leave || e.key !== 'Tab' || e.shiftKey || e.altKey || e.ctrlKey || e.metaKey) return
    e.preventDefault()
    const { selectionStart: start, selectionEnd: end } = input
    if (start === end) input.setRangeText('  ', start, end, 'end')
    else {
      const from = source.lastIndexOf('\n', start - 1) + 1
      const text = source.slice(from, end).replace(/^(?!$)/gm, '  ')
      input.setRangeText(text, from, end, 'select')
    }
    input.dispatchEvent(new Event('input', { bubbles: true }))
  }
</script>

<div class="code-editor" bind:this={wrapper}>
  <div class="frame">
    <div
      class="numbers"
      aria-hidden="true"
      style:width={'calc(' + String(starts.length).length + 'ch + 16px)'}
    >
      <div class="measure" bind:clientHeight={lineHeight}></div>
      <div style:transform={'translateY(' + shift + 'px)'}>
        {#each starts.slice(first, last) as _, i}
          {@const n = first + i + 1}
          <div
            class:current={focused && here.line === n}
            class:problem={marked.some((p) => p.line === n)}
          >
            {n}
          </div>
        {/each}
      </div>
    </div>
    <div class="body" class:composing>
      <div class="paint" aria-hidden="true">
        <pre
          style:transform={'translate(' +
            -left +
            'px,' +
            shift +
            'px)'}>{#each tokens as token}<span class={token.style}>{token.text}</span>{/each}</pre>
      </div>
      <textarea
        aria-label={label}
        aria-invalid={marked.length > 0}
        aria-describedby={problems.length ? label + '-errors' : undefined}
        spellcheck="false"
        autocapitalize="off"
        autocorrect="off"
        wrap="off"
        rows={rows || 16}
        class:large={!rows}
        {disabled}
        bind:this={input}
        bind:value
        bind:clientHeight={height}
        {oninput}
        onscroll={sync}
        onselectionchange={sync}
        onfocus={() => {
          focused = true
          escapeTab = false
          sync()
        }}
        onblur={() => {
          focused = false
          onblur?.()
        }}
        oncompositionstart={() => (composing = true)}
        oncompositionend={() => (composing = false)}
        onkeydown={keydown}></textarea>
    </div>
  </div>
  <div class="status">
    <div role="status" aria-label="シグネチャヘルプ">
      {#if help}
        <code>
          {help.name}({#each help.params as param, i}{i ? ', ' : ''}{#if i === help.active}<strong>
                {param}
              </strong>{:else}{param}{/if}{/each}){help.result}
        </code>
      {:else}
        <small class="muted">Tab で字下げ、Esc → Tab で次の項目へ</small>
      {/if}
    </div>
    <small class="muted num">{here.line}行 {here.column}列</small>
  </div>
  {#if problems.length}
    <div
      class="issues error"
      id={label + '-errors'}
      role={issues.length && issues[0].file ? 'alert' : 'status'}
    >
      {#if problems[0].file}<strong>ビルドエラー</strong>{/if}
      {#each problems as problem}
        <div>
          <button
            type="button"
            class="link"
            onclick={() => {
              if (problem.file && problem.file !== file && openFile) openFile(problem)
              else focus(offsetAt(source, problem))
            }}
          >
            {problem.file ? problem.file + '.ts ' : ''}{problem.line}行{problem.column}列
          </button>
          {problem.message}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .code-editor {
    min-width: 0;
    max-width: 100%;
  }
  .frame {
    display: flex;
    position: relative;
    border: 2px solid var(--outline);
    border-radius: var(--radius);
    background: var(--bg);
    overflow: hidden;
    font: var(--sm)/1.7 monospace;
    line-height: round(1.7em, 1px);
    tab-size: 2;
    letter-spacing: 0;
    text-autospace: no-autospace;
    text-spacing-trim: space-all;
    font-variant-ligatures: none;
    text-wrap: nowrap;
  }
  .frame:focus-within {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .numbers {
    flex: none;
    position: relative;
    background: var(--surface);
    text-align: right;
    color: var(--muted);
    user-select: none;
    overflow: hidden;
  }
  .measure {
    position: absolute;
    height: 1lh;
  }
  .numbers > div + div {
    position: absolute;
    inset: 8px 0 auto;
  }
  .numbers .current {
    color: var(--accent);
    font-weight: 700;
    background: var(--subtle);
  }
  .numbers .problem {
    background: var(--error);
    color: var(--bg);
    font-weight: 700;
  }
  .numbers > div > div {
    padding-inline: 8px;
  }
  .body {
    flex: 1;
    position: relative;
    min-width: 0;
  }
  .paint {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
  }
  textarea,
  pre {
    font: inherit;
    display: block;
    white-space: pre;
    word-break: normal;
    overflow-wrap: normal;
    padding: 8px 12px;
    border: 0;
    font-variant-ligatures: none;
    font-feature-settings: normal;
    tab-size: 2;
    text-align: left;
  }
  textarea {
    position: relative;
    background: transparent;
    color: transparent;
    caret-color: var(--text);
    outline: 0;
    min-height: 8lh;
    max-height: 75dvh;
  }
  textarea.large {
    height: clamp(16rem, 45vh, 40rem);
  }
  textarea::selection {
    background: var(--accent-fill);
    color: var(--on-accent);
  }
  .composing .paint {
    display: none;
  }
  .composing textarea {
    color: var(--text);
  }
  @media (forced-colors: active) {
    .paint {
      display: none;
    }
    textarea {
      color: CanvasText;
    }
  }
  pre :global(.keyword) {
    color: var(--code-keyword);
  }
  pre :global(.string) {
    color: var(--accent);
  }
  pre :global(.value) {
    color: var(--code-value);
  }
  pre :global(.comment) {
    color: var(--muted);
    font-style: italic;
  }
  pre :global(.invalid) {
    text-decoration: underline wavy var(--error);
    text-underline-offset: 4px;
  }
  .status {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 4px 12px;
    margin-top: 8px;
  }
  .status > div {
    min-width: 0;
  }
  .num {
    margin-left: auto;
  }
  code {
    font-size: var(--sm);
    letter-spacing: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  code strong {
    color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 4px;
    white-space: normal;
  }
  .issues {
    margin-top: 8px;
    display: grid;
    gap: 4px;
    font-size: var(--sm);
  }
  .issues button {
    color: inherit;
  }
</style>

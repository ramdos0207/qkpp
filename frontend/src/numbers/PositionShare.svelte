<script lang="ts">
  import { route, toast } from '../app'
  import { copyToClipboard, errorMessage, saveFile } from '../browser'
  import { modified, presetLabel } from '../rules/types'
  import { type Content, zones, zoneName, raw, noCpuTurnLabel } from './position'
  import { shareLink, portable, importSetup, type Incoming, maxSize } from './position-share'
  interface Props {
    current: Content
    busy: boolean
    accept: (data: Content) => void
  }

  let { current, busy, accept }: Props = $props()

  let open = $state($route[2] === 'load')
  let pending = $state<Incoming>()
  let link = $state('')
  let generated = $state('')
  let text = $state('')
  let error = $state('')
  let input = $state<HTMLInputElement>()!
  let reading = $state(false)
  $effect(() => {
    if (link && generated !== JSON.stringify(current)) link = ''
  })

  function create() {
    error = ''
    try {
      link = shareLink(current)
      generated = JSON.stringify(current)
    } catch (e) {
      error = errorMessage(e)
    }
  }
  async function copy() {
    if (await copyToClipboard(link)) {
      toast('配置のリンクをコピーしました。')
      return
    }
    input.focus()
    input.select()
    error = 'コピーできません。選択したリンクを手動でコピーしてください。'
  }
  function file() {
    error = ''
    try {
      const data = JSON.stringify(portable(current), null, 2)
      saveFile(new Blob([data], { type: 'application/json' }), 'QK++-position.json')
    } catch (e) {
      error = errorMessage(e)
    }
  }
  function check(data: string) {
    pending = undefined
    error = ''
    try {
      pending = importSetup(data, current.level)
    } catch (e) {
      error = errorMessage(e)
    }
  }
  if ($route[2] === 'load') check($route[3] || '')
  async function readFile(el: HTMLInputElement) {
    const file = el.files?.[0]
    el.value = ''
    if (!file) return
    pending = undefined
    error = ''
    reading = true
    try {
      if (file.size > maxSize) throw new Error('32KB以内の配置ファイルを選んでください。')
      check(await file.text())
    } catch (e) {
      error = (e as Error).message
    } finally {
      reading = false
    }
  }
  function reset() {
    error = link = text = ''
    pending = undefined
    open = false
    if ($route[2] === 'load')
      history.replaceState(
        history.state,
        '',
        location.pathname + location.search + '#/learn/editor',
      )
  }
  function load(useCurrent = false) {
    if (!pending) return
    const incoming = pending.data
    accept(useCurrent ? { ...incoming, settings: $state.snapshot(current.settings) } : incoming)
    reset()
  }
</script>

<details bind:open>
  <summary>配置の共有・読み込み</summary>
  <fieldset class="stack inset" disabled={busy || reading}>
    {#if pending}
      {@const d = pending.data}
      <section class="panel stack">
        <h3>読み込む前の確認</h3>
        <div class="row">
          <b>{presetLabel(d.settings)}</b>
          <span>{zoneName(d.turn)}の手番</span>
          {#if d.revolution}<span>革命中</span>{/if}
          {#if d.noCpuTurn}<span>{noCpuTurnLabel}</span>{/if}
        </div>
        {#if d.settings.base !== 10}<small>{d.settings.base}進数</small>{/if}
        {#if pending.custom}
          <p>
            元の局面にはルールの変更があります。プリセットと進数を引き継ぎます。その他の詳細設定は再現されません。
          </p>
        {/if}
        <dl>
          {#each zones(d) as z}
            <dt>{zoneName(z)}</dt>
            <dd class="number">{raw(d, z) || 'なし'}</dd>
          {/each}
          {#if d.field}<dt>出した席</dt>
            <dd>{zoneName(d.seat)}</dd>{/if}
          {#if d.jokers}<dt>Xの値</dt>
            <dd>{d.jokers}</dd>{/if}
        </dl>
        <div class="row">
          <button class="primary" onclick={() => load()}>
            {modified(d.settings) ? 'この設定で開く' : '公式設定で開く'}
          </button>
          {#if JSON.stringify(current.settings) !== JSON.stringify(d.settings)}
            <button onclick={() => load(true)}>今のルールで開く</button>
          {/if}
          <button onclick={reset}>取り消す</button>
        </div>
      </section>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <section class="stack">
      <h3>配置を渡す</h3>
      <p><b>すべての手札と山札が含まれ、渡した相手に全席の札が見えます。</b></p>
      <div class="row">
        <button onclick={create}>配置のリンクを作る</button>
        <button onclick={file}>配置ファイルを保存</button>
      </div>
      {#if link}
        <div class="row">
          <input
            class="number entry"
            readonly
            aria-label="配置のリンク"
            value={link}
            bind:this={input}
            onfocus={() => input.select()}
          />
          <button onclick={copy}>コピー</button>
        </div>
      {/if}
    </section>
    <section class="stack">
      <h3>配置を受け取る</h3>
      <form
        class="row"
        onsubmit={(event) => {
          event.preventDefault()
          check(text)
        }}
      >
        <input
          class="entry"
          aria-label="受け取った配置リンク"
          placeholder="配置のリンクを貼り付け"
          bind:value={text}
          maxlength={maxSize}
          oninput={() => (pending = undefined)}
        />
        <button disabled={!text.trim()}>読み込む</button>
      </form>
      <label class="field">
        配置ファイル（JSON）
        <input
          type="file"
          accept=".json,application/json"
          onchange={(e) => readFile(e.currentTarget)}
        />
      </label>
    </section>
  </fieldset>
</details>

<style>
  .inset {
    margin-top: 16px;
    gap: 24px;
  }
  .entry {
    flex: 1;
    min-width: min(170px, 100%);
  }
  dl {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 8px 16px;
    margin: 0;
  }
  dd {
    margin: 0;
  }
  dt {
    font-weight: 700;
  }
  section.stack {
    gap: 8px;
  }
</style>

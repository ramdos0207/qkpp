<script lang="ts">
  import { route, toast } from '../app'
  import { modified, presetLabel, systemRules } from '../rules/types'
  import { type Content, zones, zoneName, raw } from './position'
  import { shareLink, portable, importSetup, type Incoming, maxSize } from './position-share'
  export let current: Content
  export let busy: boolean
  export let accept: (data: Content) => void

  let open = $route[2] === 'load'
  let pending: Incoming | undefined
  let link = ''
  let generated = ''
  let text = ''
  let error = ''
  let input: HTMLInputElement
  let reading = false
  $: if (link && generated !== JSON.stringify(current)) link = ''

  function create() {
    error = ''
    try {
      link = shareLink(current)
      generated = JSON.stringify(current)
    } catch (e) {
      error = (e as Error).message
    }
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(link)
      toast('配置のリンクをコピーしました。')
    } catch {
      input.focus()
      input.select()
      error = 'コピーできません。選択したリンクを手動でコピーしてください。'
    }
  }
  function file() {
    error = ''
    try {
      const data = JSON.stringify(portable(current), null, 2)
      const url = URL.createObjectURL(new Blob([data], { type: 'application/json' }))
      const a = document.createElement('a')
      a.href = url
      a.download = 'QK++-position.json'
      a.click()
      setTimeout(() => URL.revokeObjectURL(url), 1000)
    } catch (e) {
      error = (e as Error).message
    }
  }
  function check(data: string) {
    pending = undefined
    error = ''
    try {
      pending = importSetup(data, current.level)
    } catch (e) {
      error = (e as Error).message
    }
  }
  if (open) check($route[3] || '')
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
    accept(useCurrent ? { ...incoming, settings: structuredClone(current.settings) } : incoming)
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
        </div>
        {#if d.settings.systemRules}
          <p>
            {d.settings.systemRules.map((id) => systemRules[id].name).join('・') ||
              '基本のルールなし'}
          </p>
        {/if}
        {#if d.settings.base !== 10}<small>{d.settings.base}進数</small>{/if}
        {#if pending.custom}
          <p>
            元の局面にはルールの変更があります。基本のルールの組み合わせと進数を引き継ぎます。独自モジュールによる追加や差し替え、配札などの詳細設定は再現されません。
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
          <button class="primary" on:click={() => load()}>
            {modified(d.settings) ? 'この設定で開く' : '公式設定で開く'}
          </button>
          {#if JSON.stringify(current.settings) !== JSON.stringify(d.settings)}
            <button on:click={() => load(true)}>今のルールで開く</button>
          {/if}
          <button on:click={reset}>取り消す</button>
        </div>
      </section>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <section class="stack">
      <h3>配置を渡す</h3>
      <p>
        <b>
          すべての手札と山札が含まれます。
        </b>リンクやファイルを渡した相手は全席の札を確認できます。基本のルールの組み合わせと進数を含みます。題名・解説・検討手順・独自モジュール・元の対局へのリンクは含みません。
      </p>
      <div class="row">
        <button on:click={create}>配置のリンクを作る</button>
        <button on:click={file}>配置ファイルを保存</button>
      </div>
      {#if link}
        <div class="row">
          <input
            class="number entry"
            readonly
            aria-label="配置のリンク"
            value={link}
            bind:this={input}
            on:focus={() => input.select()}
          />
          <button on:click={copy}>コピー</button>
        </div>
      {/if}
    </section>
    <section class="stack">
      <h3>配置を受け取る</h3>
      <form class="row" on:submit|preventDefault={() => check(text)}>
        <input
          class="entry"
          aria-label="受け取った配置リンク"
          placeholder="配置のリンクを貼り付け"
          bind:value={text}
          maxlength={maxSize}
          on:input={() => (pending = undefined)}
        />
        <button disabled={!text.trim()}>読み込む</button>
      </form>
      <label class="field">
        配置ファイル（JSON）
        <input
          type="file"
          accept=".json,application/json"
          on:change={(e) => readFile(e.currentTarget)}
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

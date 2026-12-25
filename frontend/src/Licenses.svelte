<script lang="ts">
  import type { Licenses } from '../scripts/licenses'

  const groups = [
    ['client', '画面・フォント'],
    ['math', '数の計算'],
    ['rules', 'ルール・bot'],
    ['server', '対局サーバー'],
  ] as const

  async function load(): Promise<Licenses> {
    const response = await fetch('/licenses.json')
    if (!response.ok) throw Error()
    return response.json()
  }

  let report = $state(load())
  let query = $state('')
  const keyword = $derived(query.trim().toLowerCase())
</script>

<div class="page licenses">
  <div class="spread">
    <h1>OSS ライセンス</h1>
    <a href="#/">ホームに戻る</a>
  </div>
  {#await report}
    <p class="muted" role="status">読み込み中…</p>
  {:then { entries, texts }}
    {@const matches = entries.filter((entry) =>
      (entry.name + ' ' + entry.identifier).toLowerCase().includes(keyword),
    )}
    <label class="field">
      名前・ライセンスで絞り込む
      <input type="search" bind:value={query} placeholder="例：Svelte、MIT" />
    </label>
    {#if !matches.length}
      <p role="status">該当する項目がありません。</p>
    {/if}
    {#each groups as [key, label]}
      {@const items = matches.filter((entry) => entry.group === key)}
      {#if items.length}
        <section>
          <h2>{label} <small class="muted">{items.length}件</small></h2>
          {#each items as entry (entry)}
            <details>
              <summary>
                {entry.name}
                {#if entry.version}<small class="muted">{entry.version}</small>{/if}
                <small class="muted">{entry.identifier}</small>
              </summary>
              {#if entry.name === 'Rust standard library'}
                <p>
                  <a href="/rust-copyright.html">
                    Rust 標準ライブラリの著作権表示と依存一覧（英語）
                  </a>
                </p>
              {/if}
              {#each entry.notices as index}
                <pre lang="en">{texts[index]}</pre>
              {/each}
            </details>
          {/each}
        </section>
      {/if}
    {/each}
  {:catch}
    <p class="error" role="alert">
      ライセンスを読み込めませんでした。接続を確認して再度お試しください。
    </p>
    <div><button onclick={() => (report = load())}>再読み込み</button></div>
  {/await}
</div>

<style>
  .licenses {
    max-width: 880px;
    margin-inline: auto;
  }
  h2 {
    margin-bottom: 8px;
  }
  details {
    border-bottom: 2px solid var(--line);
  }
  summary {
    padding-block: 12px;
  }
  summary::marker {
    color: var(--accent);
  }
  small {
    margin-left: 8px;
    font-weight: 400;
    letter-spacing: 0;
  }
  pre {
    padding: 16px;
    margin-bottom: 12px;
    background: var(--surface);
    border-radius: var(--radius);
    font: inherit;
    font-size: var(--sm);
    letter-spacing: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    text-wrap: wrap;
  }
</style>

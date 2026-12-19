<script lang="ts">
  import { ArrowUp, ArrowDown, X } from 'lucide-svelte'
  import { linkDefaults, selectedLinks, searchLinks } from './destinations'
  import { presets } from './rules/types'
  import type { Preferences } from './preferences'
  export let form: Preferences
  const groups = [
    ['標準', linkDefaults],
    ['対局と検討', 'history,history/all,learn/revisit,stats/numbers,events'],
    [
      'ルール作成',
      'rules,rules/compose/empty,rules/compose/standard,rules/compose/classic,rules/named,learn/editor',
    ],
    ['素数を覚える', 'stats/goals,stats/pairs,learn/drill,learn/arrange,learn/families,learn/plan'],
    ['対面で遊ぶ', 'math,math/live,events,clubs,stats/book'],
  ].filter(([, paths]) => selectedLinks(paths).length)
  let filter = ''
  $: links = selectedLinks(form.homeLinks)
  $: addable = searchLinks(filter).filter((d) => !links.includes(d))
  function move(i: number, direction: number) {
    const others = links.slice()
    const [item] = others.splice(i, 1)
    if (direction) others.splice(i + direction, 0, item)
    form.homeLinks = others.map((d) => d.path).join(',')
  }
</script>

<div class="stack">
  <h2>ロビーとbot対局</h2>
  <label class="spread">
    ホームに表示する部屋の上限
    <select bind:value={form.homeRooms}>
      {#each [3, 5, 10, 15, 20] as n}<option value={n}>{n}室</option>{/each}
    </select>
  </label>
  <small>自分の手番、参加中の部屋、招待、入れる部屋を優先します。</small>
  <div class="row">
    <label class="field">
      ホームのbot対局のルール
      <select bind:value={form.botPreset}>
        {#each Object.entries(presets) as [id, label]}<option value={id}>{label}</option>{/each}
      </select>
    </label>
    <label class="field">
      自分を含む人数
      <select bind:value={form.botSeats}>
        {#each Array(15) as _, i}<option value={i + 2}>{i + 2}人</option>{/each}
      </select>
    </label>
  </div>
  <small>時間無制限です。ログイン中にホームで公式botを選ぶとレート戦になります。</small>
  <hr />
  <div class="spread">
    <h2>よく使う機能</h2>
    <span>{links.length} / 6件</span>
  </div>
  <p>ホームと「機能を探す」に表示します。下の例から一括で選べます。</p>
  <div class="row">
    {#each groups as [title, paths]}
      <button
        aria-pressed={form.homeLinks === paths}
        class:active={form.homeLinks === paths}
        on:click={() => (form.homeLinks = paths)}
      >
        {title}
      </button>
    {/each}
  </div>
  <ol>
    {#each links as dest, i (dest.path)}
      <li>
        <b>{dest.name}</b>
        <button
          class="icon"
          aria-label={dest.name + 'を前へ'}
          disabled={!i}
          on:click={() => move(i, -1)}
        >
          <ArrowUp size={16} />
        </button>
        <button
          class="icon"
          aria-label={dest.name + 'を後ろへ'}
          disabled={i === links.length - 1}
          on:click={() => move(i, 1)}
        >
          <ArrowDown size={16} />
        </button>
        <button
          class="icon"
          aria-label={dest.name + 'を外す'}
          disabled={links.length === 1}
          on:click={() => move(i, 0)}
        >
          <X size={16} />
        </button>
      </li>
    {/each}
  </ol>
  {#if links.length < 6}
    <details>
      <summary>機能を追加する</summary>
      <div class="stack list">
        <input
          type="search"
          aria-label="追加する機能を探す"
          bind:value={filter}
          placeholder="例　数譜、ルール"
          maxlength="32"
        />
        <div class="choices">
          {#each addable as dest}
            <button
              class="link"
              on:click={() => {
                form.homeLinks = [...links, dest].map((d) => d.path).join(',')
                filter = ''
              }}
            >
              {dest.name}<small class="muted">{dest.group}</small>
            </button>
          {:else}<p>ほかの言葉でお試しください。</p>{/each}
        </div>
      </div>
    </details>
  {:else}
    <small>別の機能を追加するときは、先にどれかを外してください。</small>
  {/if}
  <label class="check">
    <input type="checkbox" bind:checked={form.findShortcut} />Ctrl / ⌘ + K で「機能を探す」を開く
  </label>
  <small>文字の入力中はブラウザの操作を優先します。</small>
</div>

<style>
  hr,
  select,
  input,
  label {
    max-width: 100%;
  }
  label {
    min-width: 0;
  }
  .spread select {
    width: auto;
  }
  ol {
    padding: 0;
    margin: 0;
  }
  li {
    display: flex;
    gap: 4px;
    align-items: center;
    padding-block: 8px;
    border-bottom: 2px solid var(--line);
  }
  li b {
    flex: 1;
  }
  button.icon {
    flex: none;
  }
  .choices {
    max-height: 264px;
    overflow: auto;
  }
  .choices button {
    width: 100%;
    display: flex;
    justify-content: space-between;
    align-items: center;
    min-height: 44px;
    text-align: left;
  }
  .list {
    padding-top: 12px;
  }
</style>

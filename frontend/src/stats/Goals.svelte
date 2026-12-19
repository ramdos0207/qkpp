<script lang="ts">
  import { features } from '../features'
  import { me, numberInfo, toast } from '../app'
  import { query } from '../query'
  import { digits } from '../numbers/notation'
  import { practiceNote } from '../numbers/practice'
  import { familyLink, withHole } from '../numbers/families'
  import { arrangeHand, arrangeLink } from '../numbers/arrange'
  import { goals, latest, drill, saveGoal, manualToken, shortToken } from './goals'
  import { saveFile } from '../play/download'
  import type { Book } from './model'

  const request = query<Book>('stats.book', { scope: 'me', handle: '' })
  let id = latest($me.id)
  let creating = false
  let title = ''
  let text = ''
  let error = ''
  let confirm = false
  let rename = ''
  let queryText = ''
  let range = ''
  let mix = true
  let limit = 30
  $: saved = $goals.find((list) => list.id === id) ?? $goals[0]
  $: byNumber = new Map(($request.data?.entries ?? []).map((e) => [e.number, e]))
  $: book = $request.data
  $: rows = (saved?.items ?? []).map((t) => {
    const n = digits(t)
    const e = byNumber.get(n)
    return {
      t,
      n,
      hnp: e?.hnp,
      done: e?.recipes.includes(t),
      seen: e?.kinds.includes('seen'),
      learned: e?.kinds.includes('learn'),
      played: e?.kinds.includes('play'),
    }
  })
  $: keyword = queryText.normalize('NFKC').toUpperCase().trim()
  $: visible = rows.filter(
    (r) =>
      (r.t.includes(keyword) || r.n.includes(keyword)) &&
      (!range ||
        (range === 'todo' && !r.played) ||
        (range === 'layout' && !r.done && !r.t.includes('0')) ||
        (range === 'seen' && r.seen && !r.played) ||
        (range === 'played' && r.played) ||
        (range === 'new' && r.hnp) ||
        (range === 'learned' && r.learned && !r.played)),
  )
  $: total = new Set(rows.map((r) => r.n)).size
  $: newCount = new Set(rows.filter((r) => r.hnp).map((r) => r.n)).size
  $: complete = new Set(rows.filter((r) => r.played).map((r) => r.n)).size
  $: pending = book?.missing.map((n) => shortToken(n, 2)).filter(Boolean) ?? []
  $: passed =
    book?.entries
      .filter((e) => e.prime && e.kinds.includes('seen') && !e.kinds.includes('play'))
      .map((e) => shortToken(e.number))
      .filter(Boolean)
      .slice(0, 200) ?? []
  $: missed =
    book?.entries
      .filter((e) => e.kinds.includes('miss'))
      .map((e) => shortToken(e.number))
      .filter(Boolean)
      .slice(0, 200) ?? []
  $: studied =
    book?.entries
      .filter((e) => e.prime && e.kinds.includes('learn') && !e.kinds.includes('play'))
      .map((e) => shortToken(e.number))
      .filter(Boolean)
      .slice(0, 200) ?? []
  $: sets = [
    { name: '未達成の2枚素数', list: pending },
    { name: 'すれ違った素数', list: passed },
    { name: '誤宣言した数', list: missed },
    { name: '学習で出して実戦ではまだの素数', list: studied },
  ]
  function reset(key: string) {
    id = key
    confirm = false
    creating = false
    error = ''
    title = ''
    text = ''
    rename = ''
    range = ''
    queryText = ''
    limit = 30
  }
  function save(op: 'add' | 'name' | 'delete' | 'remove', item?: string) {
    try {
      const isNew = creating || !saved
      const words = text
        .trim()
        .split(/[ ,、\s]+/)
        .filter(Boolean)
      const list = item ? [item] : op === 'add' ? words.map(manualToken) : []
      if (op === 'add' && !list.length) throw new Error('覚えたい数か札の並びを入力してください。')
      const result = saveGoal(isNew ? '' : saved.id, op === 'name' ? rename : title, list, op)
      if (op === 'remove') {
        error = ''
        return
      }
      if (op === 'add')
        toast(result.added ? result.added + '件追加しました。' : 'すべて登録済みです。')
      reset(op === 'delete' ? '' : result.id)
    } catch (e) {
      error = (e as Error).message
    }
  }
  function exportList() {
    saveFile(
      new Blob([visible.map((r) => r.t).join('\n') + '\n'], { type: 'text/plain;charset=utf-8' }),
      'qk-numbers.txt',
    )
  }
</script>

<div class="page">
  <div class="spread">
    <h2>覚えたい数</h2>
    <a href="#/stats/book">図鑑へ</a>
  </div>
  {#if features.learn}<div class="stack short">
      <h3>図鑑から練習</h3>
      <label class="check">
        <input type="checkbox" bind:checked={mix} />1か所だけ変えた数を混ぜる
      </label>
      {#if book}
        <div class="row">
          {#each sets as group}
            {#if group.list.length}
              <button on:click={() => drill(group.name, group.list, mix)}>
                {group.name}　{group.list.length}件
              </button>
            {/if}
          {/each}
        </div>
        <small>
          各範囲で2以上16桁以内の数を最大200件ずつ使います。すれ違った素数や暗記練習で出した数は、実戦で出すと範囲から外れます。
        </small>
      {:else if $request.error}<small role="alert" class="error">{$request.error}</small>{/if}
    </div>{/if}
  <section class="stack">
    <div class="spread">
      <h3>自分のリスト　{$goals.length} / 16件</h3>
      {#if saved}
        <div class="row">
          <select
            aria-label="覚えたい数のリスト"
            value={saved.id}
            on:change={(e) => reset(e.currentTarget.value)}
          >
            {#each $goals as g}<option value={g.id}>{g.name}（{g.items.length}件）</option>{/each}
          </select>
          <button
            on:click={() => {
              reset(saved.id)
              creating = true
            }}
            disabled={creating}
          >
            新しく作る
          </button>
        </div>
      {/if}
    </div>
    {#if saved && !creating}
      <div class="panel stack short">
        <div class="spread">
          <h3>{saved.name}</h3>
          {#if book}<small>
              実戦で出した数　{complete} / {total}種類　HNP {newCount}種類
            </small>{/if}
        </div>
        {#if book && rows.length}<progress
            aria-label="実戦で出した数の割合"
            value={complete}
            max={total}
          ></progress>{/if}
        <div class="row">
          <input
            type="search"
            bind:value={queryText}
            maxlength="32"
            placeholder="数字か札で検索"
            aria-label="リスト内を絞り込む"
          />
          {#if book}
            <select bind:value={range} aria-label="リストの出会い方">
              <option value="">すべて</option>
              <option value="todo">実戦で未使用</option>
              <option value="seen">すれ違い</option>
              <option value="learned">学習済み・実戦で未使用</option>
              <option value="layout">この並びでは未使用</option>
              <option value="played">実戦で使用</option>
              <option value="new">HNP</option>
            </select>
          {/if}
        </div>
        <div class="row">
          {#if features.learn}<button
              disabled={!visible.length}
              class="primary"
              on:click={() =>
                drill(
                  saved.name,
                  visible.map((r) => r.t),
                  mix,
                )}
            >
              表示中の{visible.length}件で暗記練習
            </button>{/if}
          <button disabled={!visible.length} on:click={exportList}>並びを保存</button>
        </div>
        <small>
          「並びを保存」は表示中の札や数だけをテキストに保存します。別の端末で追加欄に貼り付けて使えます。
        </small>
      </div>
    {/if}
    <details open={creating || !saved}>
      <summary>
        {creating || !saved ? '新しいリストを作る' : 'このリストに追加・名前を変更'}
      </summary>
      <div class="stack inside">
        {#if creating || !saved}
          <label class="field">
            リスト名<input maxlength="32" bind:value={title} placeholder="例　よく使う3枚" />
          </label>
        {/if}
        <label class="field">
          数か札の並び
          <textarea maxlength="4000" rows="3" placeholder="1213　QK　A2K　467" bind:value={text}
          ></textarea>
        </label>
        <small>
          空白かカンマで区切ります。十進数なら少ない札で作れる並びにします。1213を4枚で覚えるときはA2A3と入れます。Xを使わないと作れない場合は数字で残します。
        </small>
        <div class="row">
          <button
            disabled={!text.trim() || ((creating || !saved) && !title.trim())}
            on:click={() => save('add')}
          >
            {creating || !saved ? '作成' : '追加'}
          </button>
          {#if creating}<button on:click={() => reset(saved?.id || '')}>キャンセル</button>{/if}
        </div>
        {#if saved && !creating}
          <div class="row">
            <input
              maxlength="32"
              placeholder="新しい名前"
              aria-label="新しいリスト名"
              bind:value={rename}
            />
            <button on:click={() => save('name')} disabled={!rename.trim()}>名前を変更</button>
          </div>
          {#if confirm}
            <p>「{saved.name}」を削除しますか？　図鑑や暗記練習の記録は残ります。</p>
            <div class="row">
              <button class="danger" on:click={() => save('delete')}>削除を確定</button><button
                on:click={() => (confirm = false)}
              >
                やめる
              </button>
            </div>
          {:else}
            <div>
              <button class="link" on:click={() => (confirm = true)}>このリストを削除</button>
            </div>
          {/if}
        {/if}
      </div>
    </details>
    {#if error}<p role="alert" class="error">{error}</p>{/if}
    <small class="muted">
      この端末の利用者別に1リスト200件までです。同じ数でも札の並びが異なれば別々に登録できます。
    </small>
    {#if saved && !creating}
      {#each visible.slice(0, limit) as item (item.t)}
        {@const note = practiceNote($me.id, item.t)}
        {@const arrange = arrangeHand(item.t)}
        {@const shape = withHole(item.t)}
        <article class="stack short">
          <div class="spread">
            <div class="row">
              <button class="link num" on:click={() => numberInfo(item.n)}>{item.n}</button>
              {#if item.n !== item.t}<b class="num">{item.t}</b>{/if}
              {#if item.hnp}<span class="tag">HNP</span>{/if}
              {#if book}<small>
                  {item.done
                    ? 'この並びで達成'
                    : item.played
                      ? '実戦で使用'
                      : item.seen
                        ? 'すれ違い'
                        : item.learned
                          ? '学習済み'
                          : '実戦で未使用'}
                </small>{/if}
            </div>
            <button class="link" on:click={() => save('remove', item.t)}>外す</button>
          </div>
          {#if note}<p>{note}</p>{/if}
          {#if features.learn && (arrange || shape)}<div class="row">
              {#if arrange}<a href={arrangeLink(arrange)}>並べ替え</a>{/if}
              {#if shape}<a href={familyLink(shape)}>1枚ずつ変える</a>{/if}
            </div>{/if}
        </article>
      {:else}
        <p>表示できる数がありません。絞り込みを変えるか、数を追加してください。</p>
      {/each}
      {#if limit < visible.length}<div>
          <button on:click={() => (limit += 30)}>さらに表示</button>
        </div>{/if}
    {/if}
  </section>
</div>

<style>
  .inside {
    padding: 12px 0;
    gap: 12px;
  }
  .short {
    gap: 8px;
  }
  select,
  input,
  textarea {
    max-width: 100%;
  }
  .num {
    font-size: var(--lg);
  }
  article {
    padding-bottom: 12px;
    border-bottom: 2px solid var(--line);
  }
  article a,
  p {
    font-size: var(--sm);
  }
  progress {
    width: 100%;
  }
</style>

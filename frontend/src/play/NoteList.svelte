<script lang="ts">
  import { dateText, me, online, toast } from '../app'
  import { practice, marked } from '../revisit/schedule'
  import { query } from '../query'
  import { replayPath } from './replay'
  import { notePosition, noteStates, writeNote, type Note, type NoteState } from './notes'

  const request = query<Note[]>('stats.notes')
  let state: NoteState | '' = ''
  let text = ''
  let limit = 24
  let fold = false
  let savedLines = false
  let busy = false
  const words = (s: string) => s.normalize('NFKC').toLowerCase().trim()
  $: notes = $request.data ?? []
  $: terms = words(text).split(/\s+/)
  $: results = notes.filter((n) => {
    if (savedLines && !n.lineCount) return false
    if (state && n.state !== state) return false
    const haystack = words([n.memo, n.game?.label, ...(n.game?.names ?? [])].join(' '))
    return terms.every((word) => haystack.includes(word))
  })
  $: pool = results.filter((n) => n.game && n.index < n.game.total && n.state === 'later')
  function pick() {
    const n = pool[Math.floor(Math.random() * pool.length)]
    if (n) location.hash = replayPath(n.id, n.index, true)
  }
  async function update(n: Note, state: NoteState | 'delete') {
    if (busy) return
    if (
      state === 'delete' &&
      !confirm(
        n.lineCount
          ? 'しおりとメモ、保存した手順を削除しますか？'
          : n.memo
            ? 'しおりとメモを削除しますか？'
            : 'しおりを外しますか？',
      )
    )
      return
    busy = true
    try {
      await writeNote(n, state)
      toast(
        state === 'delete' ? 'しおりを外しました。' : '「' + noteStates[state] + '」に移しました。',
      )
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      busy = false
    }
  }
</script>

{#if $request.error}
  <p class="error">{$request.error}</p>
{:else if !$request.data}
  <p class="empty">しおりを読み込んでいます。</p>
{:else}
  <div class="stack">
    <div class="spread">
      <small class="muted">
        本人のみ ・ {notes.length} / {$me.guest ? 24 : 500}件
        {#if $me.guest}
          <br />ゲストのしおりは本日限りです。<a href="#/user/register">登録して引き継ぐ</a>
        {/if}
      </small>
      {#if pool.length}
        <button class="primary" on:click={pick}>未復習の{pool.length}問から1問解く</button>
      {/if}
    </div>
    {#if notes.length}
      <div class="row">
        {#if marked(results).length}
          <button on:click={() => practice('選んだしおり', marked(results))}>
            しおりを連続で復習
          </button>
        {/if}
        <a href="#/learn/revisit">今日の復習へ</a>
      </div>
      <div class="row">
        <input
          type="search"
          aria-label="メモ・対局者・ルールを検索"
          placeholder="メモ・対局者・ルールを検索"
          bind:value={text}
        />
        <select aria-label="しおりの分類" bind:value={state}>
          <option value="">すべてのしおり</option>
          {#each Object.entries(noteStates) as [value, label]}
            <option {value}>{label}（{notes.filter((n) => n.state === value).length}）</option>
          {/each}
        </select>
        <label class="check"><input type="checkbox" bind:checked={savedLines} />手順あり</label>
        <label class="check"><input type="checkbox" bind:checked={fold} />メモを伏せる</label>
      </div>
      <div>
        {#each results.slice(0, limit) as note (note.id + '/' + note.index)}
          {@const game = note.game}
          <article>
            <div class="details">
              <div class="row">
                <span class="tag" class:accent={note.state === 'later'}>
                  {noteStates[note.state]}
                </span>
                {#if game}
                  <b>
                    {notePosition(note.index, game.total)}{game.player ? ' ・ ' + game.player : ''}
                  </b>
                {/if}
                {#if note.lineCount}<span class="tag">手順 {note.lineCount}件</span>{/if}
                <small class="muted">更新 {dateText(note.at)}</small>
              </div>
              {#if game}
                <small class="muted">
                  {game.label} 第{game.round}局　{game.names.join(' / ')}
                  {game.count > game.names.length
                    ? ' ほか' + (game.count - game.names.length) + '人'
                    : ''}
                </small>
              {:else}
                <small class="muted">現在この対局は閲覧できません。</small>
              {/if}
              {#if note.memo && !fold}<p>{note.memo}</p>{/if}
            </div>
            <div class="choices">
              {#if game}
                <div class="row">
                  {#if note.index < game.total}
                    <a class="button" href={'#' + replayPath(note.id, note.index, true)}>
                      次の手を考える
                    </a>
                  {/if}
                  <a class="button" href={'#' + replayPath(note.id, note.index)}>局後検討</a>
                </div>
              {/if}
              <div class="row">
                {#if game && note.index < game.total}
                  <button
                    class="link"
                    disabled={busy || !$online}
                    on:click={() => update(note, note.state === 'later' ? 'reviewed' : 'later')}
                  >
                    {note.state === 'later' ? '復習済みにする' : 'あとで解くに移す'}
                  </button>
                {/if}
                <button
                  class="link"
                  on:click={() => update(note, 'delete')}
                  disabled={busy || !$online}
                >
                  しおりを外す
                </button>
              </div>
            </div>
          </article>
        {:else}
          <div class="empty">
            該当するしおりはありません。<button
              class="link"
              on:click={() => {
                savedLines = false
                state = ''
                text = ''
              }}
            >
              絞り込みを解除
            </button>
          </div>
        {/each}
      </div>
      {#if results.length > limit}
        <button on:click={() => (limit += 24)}>さらに表示（残り{results.length - limit}件）</button>
      {/if}
    {:else}
      <div class="panel stack">
        <h2>解き直したい局面を残す</h2>
        <p>局後検討で「しおりを付ける」を押すと、あとで次の手を伏せて考え直せます。</p>
        <div class="row">
          <a class="button" href="#/history">自分の対局</a><a href="#/history/archive">
            名局アーカイブから探す
          </a>
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  input[type='search'] {
    flex: 1 1 240px;
  }
  select {
    width: auto;
    max-width: 100%;
  }
  article {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 16px;
    padding-block: 16px;
    border-bottom: 2px solid var(--line);
  }
  p {
    white-space: pre-wrap;
  }
  .details,
  .choices {
    min-width: 0;
    display: grid;
    gap: 8px;
    grid-template-columns: minmax(0, 1fr);
  }
  .choices .row {
    justify-content: end;
  }
  .choices .link {
    font-size: var(--sm);
    min-height: 32px;
  }
  @media (max-width: 767px) {
    article {
      grid-template-columns: minmax(0, 1fr);
      gap: 8px;
    }
    .choices .row {
      justify-content: start;
    }
  }
</style>

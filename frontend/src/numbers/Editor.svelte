<script lang="ts">
  import { cached, remember, go, route, toast, me, call, dateText } from '../app'
  import { presets, preset, type Preset, type Settings } from '../rules/types'
  import { practiceBot, type Position, levels } from '../play/api'
  import { solver, type Proof } from './learn'
  import Card from '../Card.svelte'
  import Solution from './Solution.svelte'

  type Content = {
    hands: string[]
    deck: string
    field: string
    seat: number
    jokers: string
    turn: number
    revolution: boolean
    settings: Settings
    title: string
    collection: string
    intended: string
  }
  type Draft = { id: string; data: Content; at: number }
  const key = 'drafts.' + ($me.id || 'guest')
  let saved: Draft[] = cached(key, [])
  let draftId = ''
  let level = cached('level', 2)
  let busy = false
  let error = ''
  let storageError = ''
  let proof: Proof | undefined
  let ticket = ''
  let verified = ''
  let current = defaults()
  let own = 0
  function defaults(): Content {
    return {
      hands: ['573', 'K'],
      deck: '',
      field: '',
      seat: 1,
      jokers: '',
      turn: 0,
      revolution: false,
      settings: preset(),
      title: '',
      collection: '',
      intended: '',
    }
  }
  function fromReplay(value: Position): Content {
    return {
      ...defaults(),
      hands: value.hands.map((h) => h.join(' ')),
      deck: value.deck.join(' '),
      turn: value.turn,
      revolution: value.revolution,
      settings: value.settings,
      field: value.field?.cards.join(' ') || '',
      jokers: value.field?.jokers.join(',') || '',
      seat: value.field?.seat ?? (value.turn ? 0 : 1),
    }
  }
  if ($route[2] === 'replay') {
    try {
      current = fromReplay(JSON.parse(sessionStorage.getItem('qk.edit') || 'null'))
    } catch {
      error = '元の局面が見つかりません。リプレイから開き直してください。'
    }
  }

  // Accept compact score-like ranks as well as suit-qualified replay cards.
  function parse(text: string) {
    const raw = text
      .normalize('NFKC')
      .replace(/[\s,・·]/g, '')
      .replaceAll('1', 'A')
    const chunks = raw.match(/X|[A2-9TJQK][shdc]?/gi) ?? []
    if (chunks.join('') !== raw) return []
    return chunks.map((c) => c[0].toUpperCase() + (c[1]?.toLowerCase() || ''))
  }
  function row(text: string, optional = false) {
    const list = parse(text)
    if (!list.length && (!optional || text.trim()))
      throw new Error('札を読めません。各席に1枚以上置き、札の表記を確認してください。')
    return list
  }
  function position(value: Content): Position {
    const cards = row(value.field, true)
    const jokers = value.jokers.trim()
      ? value.jokers
          .trim()
          .split(/[\s,、]+/)
          .map(Number)
      : []
    if (cards.length && value.seat === value.turn)
      throw new Error('手番の人が場の持ち主です。別の席を指定してください。')
    if (
      cards.length > 1 &&
      value.settings.preset !== 'classic' &&
      (jokers.length !== cards.filter((c) => c === 'X').length ||
        jokers.some((n) => !Number.isInteger(n) || n < 0 || n > 13))
    ) {
      throw new Error('場のジョーカーの値が不正です。0〜13で指定してください。')
    }
    return {
      hands: value.hands.map((h) => row(h)),
      deck: row(value.deck, true),
      turn: value.turn,
      revolution: value.revolution,
      settings: value.settings,
      field: cards.length
        ? {
            cards,
            seat: value.seat,
            jokers: cards.length > 1 ? jokers : [],
            value: '',
            stair: false,
          }
        : null,
    }
  }
  function save(auto = false) {
    const value: Draft = {
      id: draftId || crypto.randomUUID(),
      data: structuredClone(current),
      at: Date.now(),
    }
    const updated = [value, ...saved.filter((d) => d.id !== value.id)].slice(0, 50)
    if (!remember(key, updated)) {
      storageError = '下書きを保存できません。画面を閉じずに端末の保存領域を確認してください。'
      return false
    }
    saved = updated
    draftId = value.id
    storageError = ''
    if (!auto) toast('下書きをこの端末に保存しました。')
    return true
  }
  function open(item?: Draft) {
    current = item ? structuredClone(item.data) : defaults()
    draftId = item?.id || ''
    ticket = verified = error = storageError = ''
    proof = undefined
    own = 0
  }
  function remove(item: Draft) {
    const updated = saved.filter((d) => d.id !== item.id)
    if (!remember(key, updated)) {
      storageError = '下書きを削除できません。端末の保存領域を確認してください。'
      return
    }
    saved = updated
    storageError = ''
    if (item.id === draftId) draftId = ''
  }
  function delSeat() {
    current.hands = current.hands.slice(0, -1)
    if (current.turn >= current.hands.length) current.turn = 0
    if (current.seat >= current.hands.length) current.seat = current.turn ? 0 : 1
    if (own >= current.hands.length) own = 0
  }
  function setTurn() {
    if (current.hands.length === 2) current.seat = current.turn ? 0 : 1
  }
  async function verify() {
    error = ''
    proof = undefined
    busy = true
    try {
      const data = position(current)
      const answer = await solver('learn.verify', { position: data })
      verified = JSON.stringify(data)
      proof = answer.proof
      ticket = answer.ticket
      if (proof?.winner !== 0) save(true)
    } catch (e) {
      error = (e as Error).message
      if (save(true)) error += ' 下書きをこの端末に保存しました。'
    } finally {
      busy = false
    }
  }
  async function practice() {
    error = ''
    busy = true
    try {
      const data = position(current)
      await practiceBot(data, level, own)
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function publish() {
    error = ''
    busy = true
    try {
      if (verified !== JSON.stringify(position(current)))
        throw new Error('局面が変わっています。公開前にもう一度検証してください。')
      const body = {
        ticket,
        title: current.title.trim(),
        collection: current.collection.trim(),
        intended: current.intended.trim(),
      }
      const result = await call('learn.publish', body)
      go('/learn/puzzles/' + result.id)
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  function matches(snapshot: string, value: Content) {
    try {
      return snapshot && snapshot === JSON.stringify(position(value))
    } catch {
      return false
    }
  }
  $: same = matches(verified, current)
</script>

<div class="stack">
  <div class="spread">
    <h2>局面エディタ</h2>
    <div class="row">
      <button on:click={() => open()} disabled={busy}>新規</button>
      <button on:click={() => save()} disabled={busy}>下書きに保存</button>
    </div>
  </div>
  {#if saved.length}
    <details>
      <summary>この端末の下書き（{saved.length}件）</summary>
      {#each saved as entry}
        <div class="spread draft">
          <button class="link" disabled={busy} on:click={() => open(entry)}>
            {entry.data.title || '無題'}　{dateText(entry.at)}
          </button>
          <button disabled={busy} on:click={() => remove(entry)}>削除</button>
        </div>
      {/each}
    </details>
  {/if}
  {#if storageError}<p class="error" role="alert">{storageError}</p>{/if}
  <fieldset class="columns" disabled={busy} aria-label="局面と作品の設定">
    <section class="stack">
      <label class="field">
        ルール
        <select
          value={current.settings.preset}
          on:change={(e) => (current.settings = preset(e.currentTarget.value as Preset))}
        >
          {#each Object.entries(presets) as [name, label]}<option value={name}>
              {label}
            </option>{/each}
        </select>
      </label>
      <p class="muted">
        札は A・2〜9・T・J・Q・K・X で指定します。スートは末尾に s・h・d・c を付けます。
      </p>
      {#each current.hands as h, i}
        <label class="field">
          {i === 0 ? '自分の手札（第1席）' : 'CPUの手札（第' + (i + 1) + '席）'}
          <input
            class="number"
            bind:value={current.hands[i]}
            placeholder="例　573"
            spellcheck="false"
          />
        </label>
        {#if h}
          <div class="row cards">
            {#each parse(h) as card}<Card {card} size={36} />{:else}<small class="error">
                使えない文字があります。
              </small>{/each}
          </div>
        {/if}
      {/each}
      <div class="row">
        <button on:click={() => (current.hands = [...current.hands, ''])}>席を追加</button>
        {#if current.hands.length > 2}<button on:click={delSeat}>最後の席を外す</button>{/if}
      </div>
      <label class="field">
        山札（左から引く順）
        <input class="number" bind:value={current.deck} placeholder="例　23" spellcheck="false" />
      </label>
      {#if current.deck}
        <div class="row cards">
          {#each parse(current.deck) as card}<Card {card} size={36} />{/each}
        </div>
      {/if}
      <div class="form-grid">
        <label class="field">
          場にある札
          <input
            class="number"
            bind:value={current.field}
            placeholder="空欄で空の場"
            spellcheck="false"
          />
        </label>
        {#if current.field}
          <label class="field">
            最後に出した席
            <select bind:value={current.seat}>
              {#each current.hands as _, i}<option value={i}>第{i + 1}席</option>{/each}
            </select>
          </label>
        {/if}
      </div>
      {#if parse(current.field).includes('X') && parse(current.field).length > 1 && current.settings.preset !== 'classic'}
        <label class="field">
          X の値（左からカンマ区切り）<input bind:value={current.jokers} />
        </label>
      {/if}
      <div class="row">
        <label class="field">
          手番<select bind:value={current.turn} on:change={() => queueMicrotask(setTurn)}>
            {#each current.hands as _, i}<option value={i}>第{i + 1}席</option>{/each}
          </select>
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={current.revolution} />革命中
        </label>
      </div>
    </section>
    <div class="page">
      <section class="panel stack">
        <h3>botと指し直す</h3>
        <div class="form-grid">
          <label class="field">
            自分の席<select bind:value={own}>
              {#each current.hands as _, i}<option value={i}>第{i + 1}席</option>{/each}
            </select>
          </label>
          <label class="field">
            強さ<select bind:value={level}>
              {#each levels.slice(1) as name, i}<option value={i + 1}>{name}</option>{/each}
            </select>
          </label>
        </div>
        <div><button on:click={practice} disabled={busy}>この局面から指す</button></div>
      </section>
      <section class="stack">
        <h3>詰めの作品を作る</h3>
        <small class="muted">2人で合計16枚まで。公式ルールで第1席の手番にしてください。</small>
        <label class="field">題名<input maxlength="60" bind:value={current.title} /></label>
        <label class="field">
          作品集（任意）<input maxlength="40" bind:value={current.collection} />
        </label>
        <label class="field">
          想定手順・解説（解答後に公開）
          <textarea maxlength="1000" rows="4" bind:value={current.intended}></textarea>
        </label>
        {#if same && proof}
          {#if proof.winner === 0}
            <strong class="accent">必勝手順を確認しました。</strong>
            <Solution {proof} classic={current.settings.preset === 'classic'} />
            {#if $me.guest}
              <p>公開には<a href="#/user">登録またはログイン</a>が必要です。</p>
            {:else}
              <button class="primary" disabled={busy || !current.title.trim()} on:click={publish}>
                作者名付きで公開
              </button>
            {/if}
          {:else}
            <p class="warning">
              {proof.winner === null ? '双方に必勝手順はありません。' : '必勝手順はありません。'}
              {#if !storageError}下書きに保存しました。{/if}札を変えてみましょう。
            </p>
            <Solution {proof} classic={current.settings.preset === 'classic'} />
          {/if}
        {/if}
        <button class:primary={!same || proof?.winner !== 0} on:click={verify} disabled={busy}>
          {busy ? '処理中…' : '必勝手順を検証'}
        </button>
      </section>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>
  </fieldset>
</div>

<style>
  .columns {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 32px;
  }
  .draft {
    border-bottom: 2px solid var(--line);
    padding: 8px 0;
  }
  .cards {
    gap: 4px;
  }
  @media (max-width: 767px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>

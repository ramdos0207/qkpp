<script lang="ts">
  import { cached, remember, go, route, toast, me, call, dateText } from '../app'
  import { presets, preset, type Preset } from '../rules/types'
  import { practiceBot, levels } from '../play/api'
  import { solver, type Proof } from './learn'
  import PositionCards from './PositionCards.svelte'
  import { defaults, fromReplay, position, type Draft, type Content } from './position'
  import Solution from './Solution.svelte'

  const key = 'drafts.' + ($me.id || 'guest')
  let saved: Draft[] = cached(key, [])
  let draftId = ''
  const level = cached('level', 2)
  let layoutId = 0
  let busy = false
  let error = ''
  let storageError = ''
  let proof: Proof | undefined
  let ticket = ''
  let verified = ''
  let current = defaults(level)
  if ($route[2] === 'replay') {
    try {
      current = fromReplay(JSON.parse(sessionStorage.getItem('qk.edit') || 'null'), level)
    } catch {
      error = '元の局面が見つかりません。リプレイから開き直してください。'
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
    current = { ...defaults(level), ...(item && structuredClone(item.data)) }
    layoutId++
    draftId = item?.id || ''
    ticket = verified = error = storageError = ''
    proof = undefined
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
      await practiceBot(data, current.level, current.own)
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
      {#key layoutId}<PositionCards bind:value={current} />{/key}
    </section>
    <div class="page">
      <section class="panel stack">
        <h3>botと指し直す</h3>
        <div class="form-grid">
          <label class="field">
            自分の席<select bind:value={current.own}>
              {#each current.hands as _, i}<option value={i}>第{i + 1}席</option>{/each}
            </select>
          </label>
          <label class="field">
            強さ<select bind:value={current.level}>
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
  @media (max-width: 767px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>

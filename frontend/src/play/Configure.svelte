<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { X } from 'lucide-svelte'
  import { me } from '../app'
  import Rules from '../rules/Rules.svelte'
  import Trial from '../rules/Trial.svelte'
  import { modified, hasRule, presetLabel, validateDraft, type Settings } from '../rules/types'
  import { accessLabels, modeLabels, type Room, type Config } from './api'
  import { proposalChanges, seating } from './setup'
  import { replaced } from './mode'

  export let room: Room
  export let busy: boolean
  export let save: (config: Config, setupRevision: number) => Promise<void>
  export let close: () => void
  export let incoming: Settings | undefined = undefined

  let draft: Config = structuredClone(
    incoming ? { ...room.config, settings: incoming } : room.config,
  )
  let original = room.config
  let seats = room.players
  let formVersion = 0
  let setupRevision = room.setupRevision
  let modal: HTMLDialogElement
  let saving = false
  let failure = ''
  let notice = incoming
    ? 'ルールを読み込みました。設定を保存すると、この部屋の参加者・観戦者がルールを確認できるようになります。'
    : ''
  let trial: { settings: Settings; seats: number } | undefined
  let testButton: HTMLButtonElement
  let lastScroll = 0
  onMount(() => modal.showModal())
  $: stale = setupRevision !== room.setupRevision
  $: if (!stale) seats = room.players
  $: onlySeats = stale && seatsChanged(room, original, seats)
  $: changingAudience =
    draft.access !== room.config.access ||
    (draft.access === 'club' && draft.club !== room.config.club)
  $: canRank = !modified(draft.settings) && room.players.every((p) => !p.guest)
  $: if (!canRank) draft.ranked = false
  $: correspondence = draft.clock.mode === 'correspondence'
  $: plan = validateDraft(draft.settings)
    ? undefined
    : seating(draft.settings, room.players.length, room.previous, draft.capacity)
  $: changes = plan && !stale ? proposalChanges(original.settings, draft.settings) : []

  async function beginTrial() {
    if (saving || stale) return
    failure = validateDraft(draft.settings)
    if (failure || !plan) return
    lastScroll = modal.scrollTop
    trial = { settings: structuredClone(draft.settings), seats: Math.min(16, plan.seats) }
    await tick()
    modal?.scrollTo(0, 0)
  }
  async function endTrial() {
    trial = undefined
    await tick()
    modal?.scrollTo(0, lastScroll)
    testButton?.focus({ preventScroll: true })
  }
  function seatsChanged(latest: Room, prior: Config, oldSeats: Room['players']) {
    // The server follows a named opener through a seat swap and clears a
    // missing opener. Preserve edits only if nothing else has changed.
    const updated = latest.config
    const originalOpener = prior.first === null ? null : oldSeats[prior.first]?.uid
    const next = latest.players.findIndex((p) => p.uid === originalOpener)
    if (updated.first !== (next < 0 ? null : next)) return false
    if (JSON.stringify(prior) !== JSON.stringify({ ...updated, first: prior.first })) return false
    return (
      oldSeats.length !== latest.players.length ||
      oldSeats.some((p, i) => p.uid !== latest.players[i]?.uid)
    )
  }
  function trackRoom() {
    original = room.config
    seats = room.players
    setupRevision = room.setupRevision
    failure = ''
  }
  function refreshSeats() {
    if (!onlySeats || busy || saving) return
    const opener = draft.first === null ? null : seats[draft.first]?.uid
    const next = room.players.findIndex((p) => p.uid === opener)
    draft.first = next < 0 ? null : next
    notice =
      opener && next < 0
        ? '先手に指定した人が退室したため、ランダムに戻しました。'
        : '席を更新しました。先手や席ごとの設定を確認してください。'
    trackRoom()
    modal.scrollTo(0, 0)
  }
  function resetDraft() {
    draft = structuredClone(room.config)
    notice = ''
    formVersion++
    trackRoom()
    modal.scrollTo(0, 0)
  }
  function setClock() {
    if (draft.clock.mode === 'correspondence') draft.clock.seconds = 86400
    else if (draft.clock.mode === 'fischer') draft.clock.seconds = 300
    else draft.clock.seconds = 60
  }
  async function submit() {
    if (saving || stale || busy) return
    failure = validateDraft(draft.settings)
    if (failure) return
    if (!Number.isSafeInteger(draft.capacity) || draft.capacity < 0 || draft.capacity === 1) {
      failure = '定員は2以上の整数、または0にしてください。'
      return
    }
    if (draft.capacity && draft.capacity < room.players.length) {
      failure = '参加者が' + room.players.length + '人います。定員を増やすか0にしてください。'
      return
    }
    if (draft.clock.mode === 'none') draft.clock.seconds = 60
    if (draft.clock.mode !== 'fischer') draft.clock.increment = 5
    if (!Number.isInteger(draft.clock.seconds) || !Number.isInteger(draft.clock.increment)) {
      failure = '持ち時間と加算時間は整数で指定してください。'
      return
    }
    if (draft.access !== 'club') draft.club = ''
    if (draft.access === 'club' && !draft.club) {
      failure = '公開先のクラブを選択してください。'
      return
    }
    // Closing an unchanged draft should not cancel everyone else's readiness.
    if (JSON.stringify(draft) === JSON.stringify(room.config)) {
      close()
      return
    }
    saving = true
    try {
      await save(draft, setupRevision)
      close()
    } catch (e) {
      failure = (e as Error).message
    } finally {
      saving = false
    }
  }
</script>

<dialog
  aria-labelledby={trial ? undefined : 'config-title'}
  aria-label={trial ? '保存前の試し対局' : undefined}
  bind:this={modal}
  data-trial={trial ? '' : undefined}
  on:cancel={(e) => {
    if (trial && e.target === modal) {
      e.preventDefault()
      void endTrial()
    }
  }}
  on:close={close}
>
  {#if trial}
    <div class="practice">
      <Trial
        settings={trial.settings}
        name={presetLabel(trial.settings) + '（保存前）'}
        seats={trial.seats}
        close={endTrial}
      />
    </div>
  {/if}
  <div class="stack" class:hidden={!!trial}>
    <div class="spread">
      <h2 id="config-title">部屋の設定</h2>
      <button class="icon" aria-label="閉じる" on:click={close}><X size={20} /></button>
    </div>
    {#if notice && !stale}<p class="warning" role="status">{notice}</p>{/if}
    <div class="form-grid">
      <label class="field">
        部屋名<input
          bind:value={draft.title}
          maxlength="40"
          placeholder="未入力ならホスト名を使用"
        />
      </label>
      <label class="field">
        定員（0で制限なし）<input type="number" min="0" step="1" bind:value={draft.capacity} />
      </label>
      <label class="field">
        公開範囲
        <select bind:value={draft.access}>
          {#each Object.entries(accessLabels) as [id, name]}
            <option value={id} disabled={id === 'club' && !$me.clubs.length}>{name}</option>
          {/each}
        </select>
      </label>
      {#if draft.access === 'club'}
        <label class="field">
          クラブ
          <select bind:value={draft.club}>
            <option value="" disabled>所属クラブを選択</option>
            {#each $me.clubs as c}<option value={c.id}>{c.name}</option>{/each}
          </select>
        </label>
      {/if}
      <label class="field">
        {replaced(draft.settings, 'diamondStart')
          ? '差し替え前の先手'
          : hasRule(draft.settings, 'diamondStart')
            ? 'ダイヤの3がないときの先手'
            : '先手'}
        <select bind:value={draft.first}>
          <option value={null}>ランダム</option>
          {#each seats as p, i}<option value={i}>{i + 1}. {p.name}</option>{/each}
        </select>
      </label>
    </div>
    <div class="form-grid">
      <label class="field">
        時計
        <select bind:value={draft.clock.mode} on:change={() => queueMicrotask(setClock)}>
          {#each Object.entries(modeLabels) as [id, name]}
            <option value={id} disabled={id === 'correspondence' && $me.guest}>{name}</option>
          {/each}
        </select>
      </label>
      {#if correspondence}
        <label class="field">
          1手あたりの時間
          <select bind:value={draft.clock.seconds}>
            {#each [1, 3, 6, 12, 24, 48, 72, 168, 336, 720] as h}<option value={h * 3600}>
                {h < 24 ? h + '時間' : h / 24 + '日'}
              </option>{/each}
          </select>
        </label>
      {:else if draft.clock.mode !== 'none'}
        <label class="field">
          持ち時間（秒）<input type="number" min="5" max="86400" bind:value={draft.clock.seconds} />
        </label>
        {#if draft.clock.mode === 'fischer'}
          <label class="field">
            1手ごとの加算（秒）<input
              type="number"
              min="1"
              max="3600"
              bind:value={draft.clock.increment}
            />
          </label>
        {/if}
      {/if}
    </div>
    {#if correspondence}<small class="muted">
        通信対局にはフレンドだけが参加できます。手番ごとに通知します。
      </small>{/if}
    <hr />
    {#key formVersion}
      <Rules bind:config={draft.settings} />
    {/key}
    {#if plan?.warning}
      <p class="warning" role="status">{plan.warning}</p>
    {:else if plan && !plan.uncertain && !hasRule(draft.settings, 'dealAll')}
      <small class="muted">
        {plan.seats}人で開始した場合　{plan.perDeck}枚 × {plan.copies}組　{hasRule(
          draft.settings,
          'draw',
        ) || hasRule(draft.settings, 'penalty')
          ? '配札後の山札'
          : '配らない札'}
        {plan.remaining}枚
      </small>
    {/if}
    {#if plan?.team && draft.capacity !== 4 && room.players.length <= 4}
      <div class="row">
        <button on:click={() => (draft.capacity = 4)}>定員を4人に合わせる</button>
      </div>
    {/if}
    {#if changes.length}
      <details class="changes">
        <summary>待合室からのルール変更　{changes.length}件</summary>
        {#each changes as line}<p class="number">{line}</p>{/each}
        <button
          on:click={() => {
            draft.settings = structuredClone(original.settings)
            formVersion++
          }}
        >
          ルールだけ元に戻す
        </button>
      </details>
    {/if}
    <div>
      <label class="check">
        <input type="checkbox" disabled={!canRank} bind:checked={draft.ranked} />レート戦
      </label>
      {#if !canRank}<small class="muted">
          レート戦には全員の登録と公式プリセットが必要です。
        </small>{/if}
    </div>
    <div class="actions">
      {#if busy}
        <p class="muted" role="status">待合室の更新後に設定を保存できます。</p>
      {:else if stale && !saving}
        <p class="error" role="alert">
          部屋の設定か席順が変わりました。最新の内容を確認してください。
        </p>
      {:else if failure}
        <p class="error" role="alert">{failure}</p>
      {:else if changingAudience}
        <p class="warning" role="status">
          公開範囲を変えると、招待リンクが更新され、チャット履歴が消えます。
        </p>
      {/if}
      <div class="spread">
        {#if stale && !saving}
          {#if onlySeats}
            <button disabled={busy} on:click={refreshSeats}>入力を残して席を更新</button>
          {/if}
          <button disabled={busy} on:click={resetDraft}>入力を破棄して読み直す</button>
        {:else if room.players.some((p) => !p.level && p.uid !== room.host)}
          <small class="muted">変更すると、参加者の準備が解除されます。</small>
        {/if}
        <div class="row buttons">
          {#if !stale}
            <button disabled={saving} on:click={beginTrial} bind:this={testButton}>
              保存前に試す
            </button>
          {/if}
          <button class="primary" disabled={saving || stale || busy} on:click={submit}>
            設定を保存
          </button>
        </div>
      </div>
    </div>
  </div>
</dialog>

<style>
  .changes {
    font-size: var(--sm);
  }
  .changes p {
    margin-top: 4px;
  }
  .changes button {
    margin-top: 12px;
  }
  dialog {
    width: 760px;
    max-width: calc(100% - 32px);
    padding: 0;
    scroll-padding-bottom: 144px;
  }
  dialog > .stack {
    padding: 24px 24px 0;
  }
  dialog[data-trial] {
    width: 1200px;
    scroll-padding-bottom: 16px;
  }
  .practice {
    padding: 24px;
  }
  .hidden {
    display: none;
  }
  .actions {
    position: sticky;
    bottom: 0;
    background: var(--bg);
    padding-block: 12px 24px;
    border-top: 2px solid var(--line);
  }
  .actions p {
    margin-bottom: 8px;
  }
  .actions small {
    flex: 1 1 160px;
  }
  .actions .buttons {
    margin-left: auto;
  }
  @media (max-width: 767px) {
    dialog > .stack {
      padding: 16px 16px 0;
    }
    .practice {
      padding: 16px;
    }
    .actions {
      padding-bottom: 16px;
    }
  }
</style>

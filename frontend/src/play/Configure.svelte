<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { X } from 'lucide-svelte'
  import { me } from '../app'
  import Rules from '../rules/Rules.svelte'
  import Trial from '../rules/Trial.svelte'
  import { modified, presets, validateDraft, type Settings } from '../rules/types'
  import { accessLabels, modeLabels, type Room, type Config } from './api'
  import { seating } from './setup'

  export let room: Room
  export let busy: boolean
  export let save: (config: Config, setupRevision: number) => Promise<void>
  export let close: () => void

  let draft: Config = structuredClone(room.config)
  let setupRevision = room.setupRevision
  let modal: HTMLDialogElement
  let saving = false
  let failure = ''
  let trial: { settings: Settings; seats: number } | undefined
  let testButton: HTMLButtonElement
  let lastScroll = 0
  onMount(() => modal.showModal())
  $: stale = setupRevision !== room.setupRevision
  $: changingAudience =
    draft.access !== room.config.access ||
    (draft.access === 'club' && draft.club !== room.config.club)
  $: canRank = !modified(draft.settings) && room.players.every((p) => !p.guest)
  $: if (!canRank) draft.ranked = false
  $: correspondence = draft.clock.mode === 'correspondence'
  $: plan = validateDraft(draft.settings)
    ? undefined
    : seating(draft.settings, room.players.length, room.previous, draft.capacity)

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
  function resetDraft() {
    draft = structuredClone(room.config)
    setupRevision = room.setupRevision
    failure = ''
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
        name={presets[trial.settings.preset] + '（保存前）'}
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
        先手
        {#if draft.settings.preset === 'classic'}
          <span>ダイヤの3を持っている人</span>
        {:else}
          <select bind:value={draft.first}>
            <option value={null}>ランダム</option>
            {#each room.players as p, i}<option value={i}>{i + 1}. {p.name}</option>{/each}
          </select>
        {/if}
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
    {#key setupRevision}
      <Rules bind:config={draft.settings} />
    {/key}
    {#if plan?.warning}
      <p class="warning" role="status">{plan.warning}</p>
    {:else if plan && !plan.uncertain && draft.settings.preset !== 'classic'}
      <small class="muted">
        {plan.seats}人で開始した場合　{plan.perDeck}枚 × {plan.copies}組　配札後の山札 {plan.remaining}枚
      </small>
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
          <button disabled={busy} on:click={resetDraft}>入力を破棄して読み直す</button>
        {:else if room.players.some((p) => !p.level && p.uid !== room.host)}
          <small class="muted">変更すると、参加者の準備が解除されます。</small>
        {/if}
        <div class="row buttons">
          <button disabled={saving || stale} on:click={beginTrial} bind:this={testButton}>
            保存前に試す
          </button>
          <button class="primary" disabled={saving || stale || busy} on:click={submit}>
            設定を保存
          </button>
        </div>
      </div>
    </div>
  </div>
</dialog>

<style>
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

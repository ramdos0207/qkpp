<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { Redo2, Undo2, X } from 'lucide-svelte'
  import { me } from '../app'
  import Rules from '../rules/Rules.svelte'
  import Trial, { type TrialDeal } from '../rules/Trial.svelte'
  import { modified, hasRule, presetLabel, validateDraft, type Settings } from '../rules/types'
  import { accessLabels, type Room, type Config } from './api'
  import ClockPicker from './ClockPicker.svelte'
  import { RuleHistory, settingsKey } from './ruleHistory'
  import { proposalChanges, seating, usesDeck } from './setup'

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
  let ruleHistory = new RuleHistory(original.settings)
  let rulesPanel: HTMLElement
  let headerHeight = 64
  let restored = ''
  let restoredAt = -1
  let setupRevision = room.setupRevision
  let modal: HTMLDialogElement
  let saving = false
  let failure = ''
  let notice = incoming
    ? 'ルールを読み込みました。設定を保存すると、この部屋の参加者・観戦者がルールを確認できるようになります。'
    : ''
  let trial: { settings: Settings; seats: number } | undefined
  let previousDeal: TrialDeal | undefined
  let testButton: HTMLButtonElement
  let lastScroll = 0
  onMount(() => modal.showModal())
  $: stale = setupRevision !== room.setupRevision
  $: if (!stale) seats = room.players
  $: onlySeats = stale && seatsChanged(room, original, seats)
  $: changingAudience =
    draft.access !== room.config.access ||
    (draft.access === 'club' && draft.club !== room.config.club)
  $: canRank =
    !room.eventPreset &&
    !modified(draft.settings) &&
    room.players.every((p) => !p.guest && p.botKind !== 'custom' && p.botKind !== 'published')
  $: if (!canRank) draft.ranked = false
  $: friendsOnly =
    !$me.guest &&
    room.players.every(
      (p) => p.level || p.uid === room.host || $me.friends.some((f) => f.id === p.uid),
    )
  $: plan = validateDraft(draft.settings)
    ? undefined
    : seating(draft.settings, room.players.length, room.previous, draft.capacity)
  $: changes = plan && !stale ? proposalChanges(original.settings, draft.settings) : []
  $: actions = ruleHistory.record(draft.settings, !!plan, editedField())

  function editedField() {
    const field = document.activeElement
    return field instanceof HTMLTextAreaElement ||
      (field instanceof HTMLInputElement && ['text', 'number'].includes(field.type))
      ? field
      : null
  }
  function showRules() {
    rulesPanel.focus({ preventScroll: true })
    rulesPanel.scrollIntoView({ block: 'start' })
  }
  async function restoreRules(direction: -1 | 1) {
    if (saving || stale) return
    const next = ruleHistory.move(direction)
    if (!next) return
    const difference = plan ? proposalChanges(draft.settings, next) : []
    restoredAt = actions.revision
    restored =
      (direction < 0 ? 'ルールを1つ戻しました。' : 'ルールの変更をやり直しました。') +
      (difference.length === 1 ? difference[0] : presetLabel(next))
    draft.settings = next
    formVersion++
    failure = ''
    await tick()
    rulesPanel?.scrollIntoView({ block: 'start' })
  }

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
    ruleHistory = new RuleHistory(room.config.settings)
    previousDeal = undefined
    restored = ''
    notice = ''
    formVersion++
    trackRoom()
    modal.scrollTo(0, 0)
  }
  async function submit() {
    if (saving || stale || busy) return
    failure = validateDraft(draft.settings)
    if (failure) return
    if (
      !Number.isSafeInteger(draft.capacity) ||
      draft.capacity < 0 ||
      draft.capacity > 16 ||
      draft.capacity === 1
    ) {
      failure = '定員は2〜16の整数、または0にしてください。'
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
    if (settingsKey(draft) === settingsKey(room.config)) {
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
  closedby="any"
  aria-labelledby={trial ? undefined : 'config-title'}
  aria-label={trial ? '保存前の試し対局' : undefined}
  bind:this={modal}
  style:scroll-padding-top={trial ? undefined : headerHeight + 12 + 'px'}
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
        bind:previousDeal
        settings={trial.settings}
        name={presetLabel(trial.settings) + '（保存前）'}
        seats={trial.seats}
        close={endTrial}
      />
    </div>
  {/if}
  <div class="stack" class:hidden={!!trial}>
    <div class="spread header" bind:clientHeight={headerHeight}>
      <h2 id="config-title">部屋の設定</h2>
      <div class="row edits">
        {#if !room.eventPreset}<button class="link" on:click={showRules}>ルールへ</button>
          <button
            class="icon"
            disabled={saving || stale || !actions.undo}
            aria-label="ルールを1つ戻す"
            title="ルールを1つ戻す"
            on:click={() => restoreRules(-1)}
          >
            <Undo2 size={18} />
          </button>
          <button
            class="icon"
            disabled={saving || stale || !actions.redo}
            aria-label="ルールの変更をやり直す"
            title="ルールの変更をやり直す"
            on:click={() => restoreRules(1)}
          >
            <Redo2 size={18} />
          </button>
        {/if}<button class="icon" aria-label="閉じる" on:click={close}><X size={20} /></button>
      </div>
    </div>
    {#if notice && !stale}<p class="warning" role="status">{notice}</p>{/if}
    <div class="layout">
      <section class="stack room">
        <h3>参加と進行</h3>
        <div class="form-grid">
          <label class="field">
            部屋名<input
              bind:value={draft.title}
              maxlength="40"
              placeholder="未入力ならホスト名を使用"
            />
          </label>
          <label class="field">
            定員（0で最大16人）<input
              type="number"
              min="0"
              max="16"
              step="1"
              bind:value={draft.capacity}
            />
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
            {hasRule(draft.settings, 'diamondStart') ? 'ダイヤの3がないときの先手' : '先手'}
            <select bind:value={draft.first}>
              <option value={null}>ランダム</option>
              {#each seats as p, i}<option value={i}>{i + 1}. {p.name}</option>{/each}
            </select>
          </label>
        </div>
        {#key setupRevision}
          <ClockPicker bind:clock={draft.clock} guest={$me.guest} {friendsOnly} />
        {/key}
        <div>
          <label class="check">
            <input type="checkbox" disabled={!canRank} bind:checked={draft.ranked} />レート戦
          </label>
          {#if !canRank}<small class="muted">
              レート戦には全員の登録と公式プリセットが必要です。
            </small>{/if}
        </div>
        <div>
          <label class="check">
            <input type="checkbox" bind:checked={draft.spectatorHands} />観戦者に手札を公開
          </label>
          <small class="muted">
            {#if !room.eventPreset && draft.settings.openHands}
              オープン戦では、この設定にかかわらず対局者と観戦者に手札を公開します。
            {:else if draft.spectatorHands && draft.access === 'public'}
              公開卓ではゲストも全員の手札を見られます。観戦者を限定するには公開範囲を変更してください。
            {:else}
              観戦者に全員の手札を表示します。対局者の画面やレートの扱いは変わりません。
            {/if}
          </small>
        </div>
      </section>
      <section
        class="stack preset"
        aria-label="ルール設定"
        tabindex="-1"
        bind:this={rulesPanel}
        on:focusout={() => ruleHistory.endInput()}
      >
        {#if restored && plan && restoredAt === actions.revision}
          <small class="accent" role="status">{restored}</small>
        {/if}
        {#if room.eventPreset}<h3>ルール</h3>
          <b>{room.label}</b><small>
            この画面で保存してもプリセットは変わりません。
          </small>{:else}{#key formVersion}
            <Rules bind:config={draft.settings} />
          {/key}{/if}
        {#if !room.players.some((p) => p.level)}
          <div class="stack custom">
            <a href={'#/rules/table/' + room.id}>公開・自作プリセットを選ぶ</a>
            <small class="muted">
              保存済みの部屋設定を引き継ぎます。自作プリセットの対局は非レートです。
            </small>
          </div>
        {/if}
        {#if !room.eventPreset}{#if plan?.warning}
            <p class="warning" role="status">{plan.warning}</p>
          {:else if plan && !plan.uncertain && !hasRule(draft.settings, 'dealAll')}
            <small class="muted">
              {plan.seats}人で開始した場合　{plan.perDeck}枚 × {plan.copies}組　{usesDeck(
                draft.settings,
              )
                ? '配札後の山札'
                : '配らない札'}
              {plan.remaining}枚
            </small>
          {/if}
        {/if}{#if plan?.team && draft.capacity !== 4 && room.players.length <= 4}
          <div class="row">
            <button on:click={() => (draft.capacity = 4)}>定員を4人に合わせる</button>
          </div>
        {/if}
        {#if changes.length}
          <section class="changes">
            <h3>待合室からのルール変更　{changes.length}件</h3>
            {#each changes as line}<p class="number">{line}</p>{/each}
            <button
              on:click={() => {
                draft.settings = structuredClone(original.settings)
                restored = ''
                formVersion++
              }}
            >
              ルールだけ元に戻す
            </button>
          </section>
        {/if}
      </section>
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
          {#if !stale && !room.eventPreset}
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
  .layout {
    display: flex;
    flex-wrap: wrap;
    align-items: start;
    gap: 24px;
  }
  .room {
    flex: 1 1 15rem;
    background: var(--surface);
    border-radius: var(--large-radius);
    padding: 16px;
  }
  .preset {
    flex: 2 1 26rem;
  }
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
    width: 1160px;
    max-width: calc(100% - 32px);
    padding: 0;
    scroll-padding-bottom: 144px;
  }
  .header {
    position: sticky;
    top: 0;
    background: var(--bg);
    z-index: 1;
    gap: 4px;
    padding-block: 8px;
    margin-block: -8px;
  }
  .edits {
    gap: 4px;
    margin-left: auto;
  }
  .edits .link {
    margin-right: 4px;
  }
  .custom {
    gap: 4px;
    font-size: var(--sm);
  }
  dialog > .stack {
    padding: 24px 24px 0;
  }
  dialog[data-trial] {
    width: 1200px;
    scroll-padding-bottom: 16px;
    scroll-padding-top: 16px;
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

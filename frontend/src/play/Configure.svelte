<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { ArrowLeft, Redo2, Undo2, X } from '@lucide/svelte'
  import { call, me, toast } from '../app'
  import Rules from '../rules/Rules.svelte'
  import Trial, { type TrialDeal } from '../rules/Trial.svelte'
  import { keepSource } from '../rules/events/projects'
  import {
    featureDescriptions,
    modified,
    hasRule,
    preset,
    presets,
    presetLabel,
    validateDraft,
    type Preset,
    type Settings,
  } from '../rules/types'
  import { accessLabels, type Room, type Config, type Template } from './api'
  import RoomFields from './RoomFields.svelte'
  import PresetPicker from './PresetPicker.svelte'
  import TemplatePicker from './TemplatePicker.svelte'
  import { RuleHistory, settingsKey } from './ruleHistory'
  import {
    compareRules,
    currentRules,
    resolvePreset,
    roomError,
    ruleName,
    type CustomPreset,
    type RoomRules,
  } from './roomConfig'
  import { seating, usesDeck } from './setup'

  interface Props {
    room: Room
    busy: boolean
    reload: () => Promise<void>
    close: () => void
    incoming?: Settings
  }

  let { room, busy, reload, close, incoming }: Props = $props()

  const titles = {
    main: '部屋の設定',
    rules: 'ルールの調整',
    presets: '自作・公開プリセット',
    templates: '部屋テンプレート',
  }
  type Page = keyof typeof titles
  const account = $me.id
  let page: Page = $state('main')
  const initial = untrack(() => room)
  const imported = untrack(() => incoming)
  const initialRules = currentRules(initial)
  let original = $state.raw(initial.config)
  let originalRules = $state.raw(initialRules)
  let originalEvent = $state.raw(initial.eventPreset)
  let seats = $state.raw(initial.players)
  let setupRevision = $state(initial.setupRevision)
  let draft: Config = $state(
    $state.snapshot(imported ? { ...initial.config, settings: imported } : initial.config),
  )
  let custom = $state(imported ? undefined : initialRules.custom)
  let ruleHistory = $state.raw(new RuleHistory(initialRules))
  let formVersion = $state(0)
  let restored = $state('')
  let restoredAt = $state(-1)
  let modal = $state<HTMLDialogElement>()!
  let heading = $state<HTMLElement>()!
  let body = $state<HTMLElement>()!
  let templatesButton = $state<HTMLButtonElement>()!
  let presetsButton = $state<HTMLButtonElement>()!
  let rulesButton = $state<HTMLButtonElement>()!
  let presetSelect = $state<HTMLSelectElement>()!
  let saving = $state(false)
  let failure = $state('')
  let notice = $state(
    imported ? 'ルールを読み込みました。保存すると参加者・観戦者にも反映されます。' : '',
  )
  let trial = $state<{ settings: Settings; seats: number }>()
  let previousDeal = $state<TrialDeal>()
  let testButton = $state<HTMLButtonElement>()!
  let lastScroll = 0
  onMount(() => modal.showModal())

  function editedField() {
    const field = document.activeElement
    return field instanceof HTMLTextAreaElement ||
      (field instanceof HTMLInputElement && ['text', 'number'].includes(field.type))
      ? field
      : null
  }

  function back(event: Event) {
    if (event.defaultPrevented || (event.target as Element).closest('dialog') !== modal) return
    if (saving || trial || page !== 'main') event.preventDefault()
    if (saving) return
    if (trial) void endTrial()
    else if (page !== 'main') void navigate('main')
  }

  async function navigate(next: Page) {
    const from = page
    page = next
    failure = ''
    await tick()
    body?.scrollTo(0, 0)
    const target =
      from === 'templates' ? templatesButton : from === 'presets' ? presetsButton : rulesButton
    if (next === 'main' && from !== 'main') (target ?? presetSelect)?.focus()
    else heading?.focus({ preventScroll: true })
  }

  function setRules(next: RoomRules, message = '') {
    draft.settings = $state.snapshot(next.settings)
    custom = next.custom
    notice = message
    failure = restored = ''
    formVersion++
    if (page !== 'main' && (page !== 'rules' || custom)) void navigate('main')
  }
  function choosePreset(choice: CustomPreset) {
    if (choice.source === 'published' && choice.id === room.botTarget && originalEvent) {
      setRules(originalRules)
      return
    }
    setRules({ settings: preset(), custom: choice })
  }
  function loadRules(t: Template) {
    setRules(
      {
        settings: t.config.settings,
        custom: t.eventBundle
          ? { source: 'template', name: t.eventBundle.preset.name, id: t.id, template: t.name }
          : undefined,
      },
      t.eventBundle ? '' : '「' + t.name + '」のルールだけを読み込みました。',
    )
  }
  function restoreRules(direction: -1 | 1) {
    if (saving || stale) return
    const next = ruleHistory.move(direction)
    if (!next) return
    const difference = ruleError ? [] : compareRules(rules, next)
    setRules(next)
    restoredAt = actions.revision
    restored =
      (direction < 0 ? 'ルールを1つ戻しました。' : 'ルールの変更をやり直しました。') +
      (difference.length === 1 ? difference[0] : ruleName(next))
    body.scrollTo(0, 0)
  }

  async function beginTrial() {
    if (saving || stale || custom) return
    if (!plan) return showError(ruleError, 'rules')
    lastScroll = body.scrollTop
    trial = { settings: $state.snapshot(draft.settings), seats: Math.min(16, plan.seats) }
    await tick()
    modal?.scrollTo(0, 0)
  }
  async function endTrial() {
    trial = undefined
    await tick()
    body?.scrollTo(0, lastScroll)
    testButton?.focus({ preventScroll: true })
  }
  function seatsChanged(latest: Room, prior: Config, oldSeats: Room['players']) {
    // The server follows a named opener through a seat swap and clears a
    // missing opener. Preserve edits only if nothing else has changed.
    const updated = latest.config
    const originalOpener = prior.first === null ? null : oldSeats[prior.first]?.uid
    const next = latest.players.findIndex((p) => p.uid === originalOpener)
    if (updated.first !== (next < 0 ? null : next)) return false
    if (settingsKey(prior) !== settingsKey({ ...updated, first: prior.first })) return false
    return (
      oldSeats.length !== latest.players.length ||
      oldSeats.some((p, i) => p.uid !== latest.players[i]?.uid)
    )
  }
  function trackRoom() {
    original = room.config
    originalRules = currentRules(room)
    originalEvent = room.eventPreset
    seats = room.players
    setupRevision = room.setupRevision
    void navigate('main')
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
  }
  function resetDraft() {
    trackRoom()
    draft = $state.snapshot(original)
    custom = originalRules.custom
    ruleHistory = new RuleHistory(originalRules)
    previousDeal = undefined
    restored = notice = ''
    formVersion++
  }

  async function showError(message: string, where: Page) {
    if (page !== where) await navigate(where)
    failure = message
    await tick()
    body?.querySelector<HTMLElement>(':invalid')?.focus()
  }

  async function submit(template?: Template) {
    if (saving || stale || busy) return
    if (template) {
      if (
        !alone ||
        !confirm(
          '「' +
            template.name +
            '」を適用しますか？（' +
            accessLabels[template.config.access] +
            '・設定とチャット履歴を置換' +
            (changed ? '・編集中の内容は破棄' : '') +
            (room.round > 1 ? '・連戦終了' : '') +
            '）',
        )
      )
        return
    } else {
      if (ruleError) return showError(ruleError, 'rules')
      const problem = roomError(draft, seats.length)
      if (problem) return showError(problem, 'main')
      // Closing an unchanged draft should not cancel everyone else's readiness.
      if (!changed) return modal.close()
    }
    saving = true
    failure = ''
    const config = $state.snapshot(draft)
    config.ranked = canRank && draft.ranked
    if (config.access !== 'club') config.club = ''
    try {
      const selection = template ? undefined : await resolvePreset(custom)
      if (!modal?.open || $me.id !== account || stale || busy) return
      const target = { id: room.id, setupRevision }
      try {
        if (template) {
          await call('play.applyTemplate', { ...target, template: template.id })
          toast('テンプレートを適用しました。')
        } else {
          await call('play.config', { ...target, config, ...selection?.data })
        }
        if (selection?.project || (originalEvent && (template || custom?.source !== 'current')))
          keepSource(account, room.id, selection?.project)
      } finally {
        await reload()
      }
      modal.close()
    } catch (e) {
      failure = (e as Error).message
    } finally {
      saving = false
    }
  }
  const stale = $derived(setupRevision !== room.setupRevision)
  $effect(() => {
    if (!stale) seats = room.players
  })
  const onlySeats = $derived(
    stale &&
      settingsKey(originalEvent) === settingsKey(room.eventPreset) &&
      seatsChanged(room, original, seats),
  )
  const alone = $derived(room.players.every((p) => p.level || p.uid === room.host))
  const changingAudience = $derived(
    draft.access !== original.access || (draft.access === 'club' && draft.club !== original.club),
  )
  const canRank = $derived(
    !custom &&
      !modified(draft.settings) &&
      seats.every((p) => !p.guest && p.botKind !== 'custom' && p.botKind !== 'published'),
  )
  const ruleError = $derived(custom ? '' : validateDraft(draft.settings))
  const plan = $derived(custom || ruleError ? undefined : seating(draft.settings, seats.length))
  const rules = $derived({ settings: draft.settings, custom })
  const changes = $derived(ruleError || stale ? [] : compareRules(originalRules, rules))
  let actions = $state.raw({ revision: 0, undo: false, redo: false })
  $effect.pre(() => {
    actions = ruleHistory.record($state.snapshot(rules), !ruleError, editedField())
  })
  const editing = $derived(page === 'main' || page === 'rules')
  const changed = $derived(
    !!changes.length || !!ruleError || settingsKey(draft) !== settingsKey(original),
  )
</script>

{#snippet undoRedo()}
  <div class="row history">
    <button
      class="icon"
      disabled={saving || stale || !actions.undo}
      aria-label="ルールを1つ戻す"
      title="ルールを1つ戻す"
      onclick={() => restoreRules(-1)}
    >
      <Undo2 size={18} />
    </button>
    <button
      class="icon"
      disabled={saving || stale || !actions.redo}
      aria-label="ルールの変更をやり直す"
      title="ルールの変更をやり直す"
      onclick={() => restoreRules(1)}
    >
      <Redo2 size={18} />
    </button>
  </div>
{/snippet}

{#snippet summary()}
  {#if plan?.warning}
    <small class="warning" role="status">{plan.warning}</small>
  {:else if plan}
    <small class="row plan">
      <span class="num">{plan.seats}人で開始</span>
      <span class="num">{plan.perDeck}枚 × {plan.copies}組</span>
      {#if hasRule(draft.settings, 'dealAll')}
        <span>{featureDescriptions.dealAll.name}</span>
      {:else}
        <span class="num">配札 {draft.settings.handSize}枚</span>
        <span class="num">
          {usesDeck(draft.settings) ? '配札後の山札' : '配らない札'}
          {plan.remaining}枚
        </span>
      {/if}
    </small>
  {/if}
{/snippet}

<dialog
  closedby="any"
  aria-labelledby={trial ? undefined : 'config-title'}
  aria-label={trial ? '保存前の試し対局' : undefined}
  bind:this={modal}
  data-trial={trial ? '' : undefined}
  onkeydown={(event) => {
    if (event.key === 'Escape' && !event.isComposing) back(event)
  }}
  oncancel={back}
  onclose={close}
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
  <div class="shell" class:hidden={!!trial}>
    <div class="row header" class:main={page === 'main'}>
      {#if page !== 'main'}
        <button
          class="icon"
          disabled={saving}
          aria-label="部屋の設定に戻る"
          title="部屋の設定に戻る"
          onclick={() => navigate('main')}
        >
          <ArrowLeft size={20} />
        </button>
      {/if}
      <h2 id="config-title" tabindex="-1" bind:this={heading}>{titles[page]}</h2>
      {#if page === 'main'}
        <button
          bind:this={templatesButton}
          class="templates"
          disabled={saving}
          onclick={() => navigate('templates')}
          aria-label="テンプレートを使う"
        >
          <span>テンプレート<span class="verb">を使う</span></span>
        </button>
        <button class="icon" aria-label="閉じる" disabled={saving} onclick={() => modal.close()}>
          <X size={20} />
        </button>
      {:else if page === 'rules'}
        {@render undoRedo()}
      {/if}
    </div>

    <div class="body" bind:this={body} inert={saving} onfocusout={() => ruleHistory.endInput()}>
      {#if page === 'presets'}
        <PresetPicker choose={choosePreset} />
      {:else if page === 'templates'}
        <TemplatePicker {alone} disabled={busy || stale || saving} {loadRules} apply={submit} />
      {:else}
        {#if notice && !stale}<small class="accent" role="status">{notice}</small>{/if}
        {#if page === 'main'}
          <section class="stack selection">
            <div class="row pick">
              {#if custom}
                <div class="chosen">
                  <small class="muted">
                    {#if custom.source === 'published'}公開プリセット　作者　{custom.author}
                    {:else if custom.source === 'draft'}この端末の下書き
                    {:else if custom.source === 'template'}部屋テンプレート　{custom.template}
                    {:else}自作プリセット{/if}
                  </small>
                  <h3>{ruleName(rules)}</h3>
                </div>
              {/if}
              <label class="field" class:switcher={!!custom}>
                <span class:sr-only={!!custom}>{custom ? '公式に切り替え' : '公式プリセット'}</span>
                <select
                  bind:this={presetSelect}
                  value={custom ? '' : draft.settings.preset}
                  onchange={(e) => setRules({ settings: preset(e.currentTarget.value as Preset) })}
                >
                  {#if custom}<option value="" disabled>公式に切り替え</option>{/if}
                  {#each Object.entries(presets) as [id, name]}<option value={id}>
                      {name}
                    </option>{/each}
                </select>
              </label>
              <button bind:this={presetsButton} onclick={() => navigate('presets')}>
                自作・公開から選ぶ
              </button>
              {#if !custom}<button bind:this={rulesButton} onclick={() => navigate('rules')}>
                  ルールを調整
                </button>{/if}
            </div>
            {#if custom}
              {#if custom.source === 'current'}
                <small class="muted">
                  {originalEvent?.actions
                    .map((a) => (typeof a.label === 'string' ? a.label : a.id))
                    .join('・')}
                </small>
              {/if}
            {:else}
              {@render summary()}
              {#if modified(draft.settings)}
                <div class="row">
                  <small class="accent">公式の設定から変更あり</small>
                  <button
                    class="link"
                    onclick={() => setRules({ settings: preset(draft.settings.preset) })}
                  >
                    公式の設定に戻す
                  </button>
                </div>
              {/if}
            {/if}
          </section>
        {/if}
        {#if changes.length || (page === 'main' && (actions.undo || actions.redo))}
          <div class="row review">
            {#if changes.length}
              <details>
                <summary>待合室からのルール変更　{changes.length}件</summary>
                {#each changes as line}<p class="number">{line}</p>{/each}
              </details>
              <button class="link" onclick={() => setRules(originalRules)}>
                ルールだけ元に戻す
              </button>
            {/if}
            {#if page === 'main'}{@render undoRedo()}{/if}
          </div>
        {/if}
        {#if restored && restoredAt === actions.revision}
          <small class="accent" role="status">{restored}</small>
        {/if}
        {#if page === 'rules'}
          <section class="stack" aria-label="ルール設定">
            {@render summary()}
            {#key formVersion}<Rules bind:config={draft.settings} />{/key}
          </section>
        {:else if ruleError}
          <p class="error" role="alert">{ruleError}</p>
        {/if}
      {/if}
      <div hidden={page !== 'main'}>
        {#key setupRevision}
          <RoomFields bind:draft {seats} host={room.host} {canRank} custom={!!custom} />
        {/key}
      </div>
    </div>

    {#if editing || failure || stale || busy || saving}
      <div class="actions">
        {#if saving}
          <p role="status">設定を保存しています。</p>
        {:else if busy}
          <p class="muted" role="status">待合室の更新後に設定を保存できます。</p>
        {:else if stale}
          <p class="error" role="alert">
            部屋の設定か席順が変わりました。最新の内容を確認してください。
          </p>
        {:else if failure}
          <p class="error" role="alert">{failure}</p>
        {:else if editing}
          {#if changingAudience}
            <p class="warning" role="status">
              公開範囲を変えると、招待リンクが更新され、チャット履歴が消えます。
            </p>
          {/if}
          {#if original.ranked && !canRank}
            <p class="warning" role="status">保存すると非レート戦になります。</p>
          {/if}
          {#if changes.length && room.round > 1}
            <p class="warning">ルールを変更すると連戦が終了し、通算成績がリセットされます。</p>
          {/if}
        {/if}
        {#if stale && !saving}
          <div class="row">
            {#if onlySeats}
              <button disabled={busy} onclick={refreshSeats}>入力を残して席を更新</button>
            {/if}
            <button disabled={busy} onclick={resetDraft}>入力を破棄して読み直す</button>
            <button class="primary" disabled>設定を保存</button>
          </div>
        {:else if editing}
          <div class="spread">
            {#if changed && !alone}
              <small class="muted">変更すると、参加者の準備が解除されます。</small>
            {/if}
            <div class="row buttons">
              {#if !custom}
                <button disabled={saving} onclick={beginTrial} bind:this={testButton}>
                  保存前に試す
                </button>
              {/if}
              <button class="primary" disabled={saving || stale || busy} onclick={() => submit()}>
                設定を保存
              </button>
            </div>
          </div>
        {/if}
      </div>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: 880px;
    max-width: calc(100% - 32px);
    padding: 0;
    --inset: 24px;
  }
  dialog[data-trial] {
    width: 1200px;
    scroll-padding: 16px;
  }
  .practice {
    padding: var(--inset);
  }
  .shell {
    display: flex;
    flex-direction: column;
    max-height: calc(100dvh - 32px);
  }
  .hidden {
    display: none;
  }
  .header {
    padding: 16px var(--inset);
    flex-wrap: nowrap;
  }
  h2 {
    flex: 1;
  }
  .main h2 {
    flex: 1 0 max-content;
  }
  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: 16px;
    overflow-y: auto;
    padding: 4px var(--inset) 24px;
    scroll-padding: 12px;
  }
  .selection {
    gap: 8px;
    background: var(--surface);
    border-radius: var(--large-radius);
    padding: 16px;
    margin-bottom: 8px;
  }
  .pick {
    align-items: end;
  }
  .pick label,
  .chosen {
    flex: 1 1 16rem;
  }
  .pick .switcher {
    flex: 1 1 12rem;
  }
  .pick button {
    flex: 1 0 auto;
  }
  .plan {
    gap: 4px 16px;
    color: var(--muted);
  }
  .review {
    font-size: var(--sm);
    gap: 8px 16px;
  }
  .history {
    margin-left: auto;
    flex-wrap: nowrap;
    gap: 4px;
  }
  .actions {
    font-size: var(--sm);
    padding: 16px var(--inset);
    border-top: 2px solid var(--line);
    max-height: 40dvh;
    overflow: auto;
    flex: none;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .actions small {
    flex: 1 1 160px;
  }
  .buttons {
    margin-left: auto;
  }
  .primary {
    min-width: 9rem;
  }
  @media (max-width: 767px) {
    dialog {
      --inset: 16px;
    }
    .header {
      gap: 4px;
      padding: 12px;
    }
    .header h2 {
      font-size: var(--md);
    }
    .templates {
      padding-inline: 4px;
      letter-spacing: 0;
    }
    .verb {
      display: none;
    }
    .selection {
      padding: 12px;
    }
    .pick button {
      padding-inline: 8px;
    }
    .buttons {
      width: 100%;
    }
    .buttons button {
      flex: 1 1 auto;
      min-width: 0;
    }
  }
</style>

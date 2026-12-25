<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { cached, go, route, toast, me, call, storageKey } from '../app'
  import {
    presets,
    preset,
    modified,
    isClassic,
    presetLabel,
    type Settings,
    type Preset,
  } from '../rules/types'
  import Rules from '../rules/Rules.svelte'
  import { openRuleEditor } from '../rules/launch'
  import RuleDetails from '../play/RuleDetails.svelte'
  import { practiceBot, botLevels, type Position } from '../play/api'
  import { cardsOnly } from '../play/mode'
  import { solver, type Proof } from './learn'
  import PositionCards from './PositionCards.svelte'
  import PositionCut from './PositionCut.svelte'
  import PositionReference from './PositionReference.svelte'
  import PositionLab from './PositionLab.svelte'
  import {
    countCards,
    defaults,
    fromReplay,
    position,
    type PuzzlePosition,
    type Draft,
    type Content,
    type Recording,
  } from './position'
  import { storedPlan, type Plan } from './position-lab'
  import Solution from './Solution.svelte'
  import { takePosition } from './api'
  import { sheetPath } from './sheet-navigation'
  import PositionDrafts from './PositionDrafts.svelte'
  import PositionShare from './PositionShare.svelte'
  import {
    attached,
    drafts,
    preserve,
    removeDraft,
    resume,
    saveDraft,
    type Editing,
  } from './position-drafts'

  interface Props {
    analyzing?: boolean
  }

  let { analyzing = $bindable(false) }: Props = $props()
  const owner = $me.id || 'guest'
  const key = 'drafts.' + owner
  let saved = $state(drafts(key))
  const level = cached('level', 2)
  const restored = resume(owner)
  let source = $state(restored?.source)
  let reference = $state(restored?.reference)
  let previous = $state<Editing>()
  let removed = $state<Draft>()
  let info = $state(restored ? 'このタブで編集中の局面を復元しました。' : '')
  let layoutId = $state(0)
  let working = $state(false)
  let dealing = $state(false)
  const busy = $derived(working || dealing)
  let error = $state('')
  let storageError = $state('')
  let proof = $state<Proof>()
  let ticket = ''
  let verified = $state('')
  let current = $state(restored?.data ?? defaults(level))
  let ruleChoices = $state(false)
  let priorRules = $state<Settings>()
  let trial = $state<PuzzlePosition>()
  let plan = $state<Plan>()
  let resumeButton = $state<HTMLButtonElement>()!
  let trialButton = $state<HTMLButtonElement>()!
  let proofButton = $state<HTMLButtonElement>()!
  let launchError = $state('')
  let backToSheet = $state('')
  if ($route[2] === 'replay') {
    try {
      const pending = takePosition(owner)
      if (pending) {
        if (restored) previous = restored
        const replay = fromReplay(pending, level)
        if (pending.sheet) replay.title = '数譜の検討'
        current = replay
        source = undefined
        reference = pending.reference?.length
          ? { log: pending.reference, symbolsOnly: cardsOnly(pending.settings) }
          : undefined
        info =
          '元の手番を自分の席にして開きました。ドロー・パス済みなどの途中経過は引き継ぎません。'
        if (pending.sheet) {
          backToSheet = sheetPath()
          info =
            '数譜の検討用の配置です。未記録の山札や再利用する札の順序は必要に応じて調整してください。'
          if (pending.sheet.log.length) analyze({ ...storedPlan(pending.sheet), origin: 'sheet' })
        }
      } else if (!restored) {
        error = 'このタブに元の局面がありません。局後検討から開き直してください。'
      }
    } catch {
      error = '元の局面が見つかりません。局後検討から開き直してください。'
    }
  }
  function checkpoint() {
    preserve(owner, $state.snapshot({ data: current, source, reference }))
  }
  onMount(() => {
    function refresh(event: StorageEvent) {
      if (event.key === storageKey(key) || event.key === null) saved = drafts(key)
    }
    window.addEventListener('storage', refresh)
    window.addEventListener('pagehide', checkpoint)
    return () => {
      checkpoint()
      window.removeEventListener('storage', refresh)
      window.removeEventListener('pagehide', checkpoint)
    }
  })
  const custom = $derived(modified(current.settings))
  $effect(() => {
    analyzing = !!trial
  })
  const original = $derived(saved.find((d) => d.id === source?.id && d.at === source?.at))
  const recording = $derived(attached(original, current))
  const compareWith = $derived(
    reference ??
      (!recording && original?.recording?.log?.length
        ? {
            log: original.recording.log.slice(0, 32),
            symbolsOnly: cardsOnly(original.data.settings),
          }
        : undefined),
  )
  const count = $derived(countCards(current))
  const issues = $derived(
    [
      custom && '公式プリセットへの切り替え',
      current.hands.length !== 2 && '2人用への変更',
      current.turn !== 0 && '第1席を手番にする操作',
      count > 16 && '札をあと' + (count - 16) + '枚減らす操作',
    ].filter(Boolean),
  )

  function showRules() {
    if (!ruleChoices) priorRules = $state.snapshot(current.settings)
    ruleChoices = !ruleChoices
  }
  function changeRules(settings: Settings) {
    priorRules = $state.snapshot(current.settings)
    current.settings = settings
    ruleChoices = false
    launchError = error = ''
  }
  function selectPreset(id: string) {
    if (Object.hasOwn(presets, id)) changeRules(preset(id as Preset))
  }
  function analyze(verifiedLine?: Plan) {
    launchError = ''
    try {
      trial = $state.snapshot(position(current))
      plan = verifiedLine
      window.scrollTo(0, 0)
    } catch (e) {
      launchError = (e as Error).message
    }
  }
  async function closeTrial() {
    trial = undefined
    await tick()
    if (plan?.origin) trialButton?.focus()
    else if (plan?.saved) resumeButton?.focus()
    else if (plan) proofButton?.focus()
    else trialButton?.focus()
    plan = undefined
  }
  function saveTrial(value: Position, index: number) {
    const data = fromReplay({ ...value, noCpuTurn: current.noCpuTurn }, current.level)
    const suffix = '　' + index + '手目'
    data.title = (current.title || '検討').slice(0, 60 - suffix.length) + suffix
    data.collection = current.collection
    saved = saveDraft(key, $state.snapshot(data)).entries
  }
  function saveRecording(line: Recording, name: string) {
    const suffix = '　' + line.log.length + '手'
    const title = name || (current.title || '検討').slice(0, 60 - suffix.length) + suffix
    saved = saveDraft(
      key,
      $state.snapshot({ ...current, title }),
      undefined,
      $state.snapshot(line),
    ).entries
  }

  function save(auto = false) {
    try {
      const { entry, entries, forked, stale } = saveDraft(key, $state.snapshot(current), source)
      saved = entries
      source = { id: entry.id, at: entry.at }
      info = stale
        ? '別の画面で下書きが変わったため、新しい下書きに保存しました。'
        : forked
          ? '元の手順を残して別の下書きに保存しました。'
          : ''
      storageError = ''
      if (!auto) toast(info || '下書きをこの端末に保存しました。')
      return true
    } catch (e) {
      storageError = (e as Error).message
      return false
    }
  }
  function setWorking(next: Editing, message = '') {
    previous = { data: $state.snapshot(current), source, reference }
    current = $state.snapshot(next.data)
    source = next.source
    reference = next.reference
    info = message
    layoutId++
    ruleChoices = false
    priorRules = undefined
    launchError = ''
    ticket = verified = error = storageError = ''
    proof = undefined
  }
  function open(item?: Draft) {
    if (item) setWorking({ data: item.data, source: { id: item.id, at: item.at } })
    else setWorking({ data: defaults(level) })
  }
  function cut(data: Content) {
    setWorking(
      { data },
      '解く側を第1席にして別の草案を開きました。「前の編集に戻る」で元の配置に戻れます。',
    )
    window.scrollTo(0, 0)
  }
  function duplicate(item?: Draft) {
    const data = $state.snapshot(item?.data ?? current)
    data.title = (data.title || '無題').slice(0, 56) + 'の複製'
    try {
      const result = saveDraft(
        key,
        data,
        undefined,
        $state.snapshot(item ? item.recording : recording),
      )
      saved = result.entries
      open(result.entry)
      toast('下書きを複製して開きました。')
    } catch (e) {
      storageError = (e as Error).message
    }
  }
  function remove(item: Draft) {
    try {
      saved = removeDraft(key, item)
      removed = item
      storageError = ''
      if (item.id === source?.id) source = undefined
    } catch (e) {
      saved = drafts(key)
      storageError = (e as Error).message
    }
  }
  function restoreDeleted() {
    if (!removed) return
    try {
      saved = saveDraft(
        key,
        $state.snapshot(removed.data),
        undefined,
        $state.snapshot(removed.recording),
      ).entries
      removed = undefined
      storageError = ''
    } catch (e) {
      storageError = (e as Error).message
    }
  }
  async function verify() {
    error = ''
    proof = undefined
    working = true
    try {
      const data = position(current)
      if (issues.length) throw new Error('詰めの検証には、' + issues.join('、') + 'が必要です。')
      const answer = await solver('learn.verify', { position: data })
      verified = JSON.stringify(data)
      proof = answer.proof
      ticket = answer.ticket
      if (proof?.winner !== 0) save(true)
    } catch (e) {
      error = (e as Error).message
      if (save(true)) error += ' 下書きをこの端末に保存しました。'
    } finally {
      working = false
    }
  }
  async function practice() {
    launchError = ''
    working = true
    try {
      const data = position(current)
      await practiceBot(data, current.level, current.own)
    } catch (e) {
      launchError = (e as Error).message
    } finally {
      working = false
    }
  }
  async function publish() {
    error = ''
    working = true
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
      working = false
    }
  }
  function matches(snapshot: string, value: Content) {
    try {
      return snapshot && snapshot === JSON.stringify(position(value))
    } catch {
      return false
    }
  }
  const same = $derived(matches(verified, current))
  const publishDisabled = $derived(busy || $me.guest || !current.title.trim())
</script>

{#if trial}
  <PositionLab
    setup={trial}
    initialLevel={current.level}
    {plan}
    {backToSheet}
    bind:intended={current.intended}
    {saveRecording}
    close={closeTrial}
    save={saveTrial}
  />
{/if}
<div hidden={!!trial}>
  <div class="stack">
    <div class="spread">
      <h2>局面エディタ</h2>
      <div class="row">
        {#if backToSheet}<a href={'#' + backToSheet}>元の数譜に戻る</a>{/if}
        <button onclick={() => open()} disabled={busy}>新規</button>
        <button onclick={() => save()} disabled={busy}>下書きに保存</button>
      </div>
    </div>
    <div class="row options">
      <label class="field title">
        題名<input maxlength="60" disabled={busy} bind:value={current.title} placeholder="無題" />
      </label>
      {#if source}<button onclick={() => duplicate()} disabled={busy}>複製して開く</button>{/if}
      {#if previous}<button
          class="link"
          disabled={busy}
          onclick={() => previous && setWorking(previous)}
        >
          前の編集に戻る
        </button>{/if}
    </div>
    {#if info}<small class="muted" role="status">{info}</small>{/if}
    {#if saved.length}
      <PositionDrafts
        {busy}
        entries={saved}
        current={source?.id || ''}
        load={open}
        {duplicate}
        {remove}
      />
    {/if}
    {#if removed}
      <div class="row">
        <small>「{removed.data.title || '無題'}」を削除しました。</small>
        <button class="link" disabled={busy} onclick={restoreDeleted}>元に戻す</button>
        <button class="link" onclick={() => (removed = undefined)}>閉じる</button>
      </div>
    {/if}
    <PositionShare
      {current}
      {busy}
      accept={(data) => setWorking({ data }, '読み込んだ配置を開きました。')}
    />
    {#if storageError}<p class="error" role="alert">{storageError}</p>{/if}
    <fieldset
      class="columns"
      class:editing={ruleChoices}
      disabled={busy}
      aria-label="局面と作品の設定"
    >
      <section class="stack rule-settings">
        {#if !ruleChoices}
          <label class="field">
            ルール
            <select
              value={current.settings.preset}
              onchange={(e) => selectPreset(e.currentTarget.value)}
            >
              {#each Object.entries(presets) as [name, label]}<option value={name}>
                  {label}
                </option>{/each}
            </select>
          </label>
          {#if custom}
            <div class="row">
              <b>改変あり</b>
            </div>
            <RuleDetails settings={current.settings} />
          {/if}
        {/if}
        <div class="row">
          <button aria-expanded={ruleChoices} onclick={showRules}>
            {ruleChoices ? '設定を閉じる' : '配札・判定を変更'}
          </button>
          {#if custom}
            <button class="link" onclick={() => changeRules(preset(current.settings.preset))}>
              公式に戻す
            </button>
          {/if}
          {#if ruleChoices || custom}
            <button
              class="link"
              onclick={() =>
                openRuleEditor($state.snapshot(current.settings), 'edit', '', current.hands.length)}
            >
              ルールだけを複製して編集
            </button>
          {/if}
          {#if priorRules && JSON.stringify(priorRules) !== JSON.stringify(current.settings)}
            <button class="link" onclick={() => priorRules && changeRules(priorRules)}>
              前のルールと入れ替える
            </button>
          {/if}
        </div>
        {#if ruleChoices}
          <small class="muted">
            札と手番は下の配置が優先されます。配り直しや席の交換はありません。
          </small>
          <Rules bind:config={current.settings} />
        {/if}
      </section>
      {#key layoutId}<PositionCards bind:value={current} bind:dealing />{/key}
      <div class="page">
        <section class="stack">
          <h3>サーバーで検討</h3>
          <div class="row">
            {#if recording}
              <button
                bind:this={resumeButton}
                class="primary"
                onclick={() => recording && analyze(storedPlan(recording))}
              >
                検討を再開（{recording.cursor} / {recording.log.length}手）
              </button>
            {/if}
            <button bind:this={trialButton} class:primary={!recording} onclick={() => analyze()}>
              ここから手を試す
            </button>
          </div>
          {#if original?.recording && !recording}
            <small class="muted">
              ルールか配置が変わりました。保存すると元の手順を残して別の下書きになります。
            </small>
          {/if}
        </section>
        {#if launchError}<p class="error" role="alert">{launchError}</p>{/if}
        {#if compareWith}
          {#key JSON.stringify( [layoutId, current.settings, current.hands, current.deck, current.field, current.jokers, current.turn, current.seat, current.revolution, current.noCpuTurn] )}
            <PositionReference
              value={current}
              source={compareWith}
              open={(record) => analyze({ ...storedPlan(record), origin: 'compared' })}
            />
          {/key}
        {/if}
        {#if !current.noCpuTurn}
          <section class="panel stack">
            <h3>botと指し直す</h3>
            <small>招待制・時間無制限の練習対局です。</small>
            <div class="form-grid">
              <label class="field">
                自分の席<select bind:value={current.own}>
                  {#each current.hands as _, i}<option value={i}>第{i + 1}席</option>{/each}
                </select>
              </label>
              <label class="field">
                強さ<select bind:value={current.level}>
                  {#each botLevels(current.settings) as name, i}
                    <option value={i + 1}>{name}</option>
                  {/each}
                </select>
              </label>
            </div>
            <div><button onclick={practice} disabled={busy}>この局面から指す</button></div>
          </section>
        {/if}
        <section class="stack">
          <h3>詰めの作品を作る</h3>
          <small class="muted">
            {current.noCpuTurn
              ? '自分の手札・山札・場'
              : '2人'}で合計16枚まで。公式ルールで第1席が解く側です。現在は{count}枚です。
          </small>
          {#if issues.length}
            <p>検証には、{issues.join('、')}が必要です。</p>
            {#key JSON.stringify( [current.hands, current.field, current.seat, current.turn, current.deck, current.settings.preset, current.noCpuTurn] )}
              <PositionCut value={current} accept={cut} />
            {/key}
          {/if}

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
            {:else}
              <p class="warning">
                {current.noCpuTurn
                  ? 'CPUに手番を渡さずに上がる手順はありません。'
                  : proof.winner === null
                    ? '双方に必勝手順はありません。'
                    : '必勝手順はありません。'}
                {#if !storageError}下書きに保存しました。{/if}
              </p>
            {/if}
            {#if !current.noCpuTurn || proof.winner === 0}
              <Solution
                {proof}
                classic={isClassic(current.settings)}
                noCpuTurn={current.noCpuTurn}
              />
              {#if proof.line.length > 0 && proof.line.length <= 512}
                <button bind:this={proofButton} onclick={() => analyze(proof)}>
                  検証手順を卓で見る
                </button>
              {/if}
            {/if}
            {#if proof.winner === 0}
              {#if publishDisabled}
                <p id="publish-reason" role="status">
                  {#if busy}
                    処理中です。しばらくお待ちください。
                  {:else}
                    {#if $me.guest}公開には<a href="#/user">登録またはログイン</a>が必要です。{/if}
                    {#if !current.title.trim()}題名を入力してください。{/if}
                  {/if}
                </p>
              {/if}
              <button
                class="primary"
                disabled={publishDisabled}
                aria-describedby={publishDisabled ? 'publish-reason' : undefined}
                onclick={publish}
              >
                公開
              </button>
            {/if}
          {/if}
          <button class:primary={!same || proof?.winner !== 0} onclick={verify} disabled={busy}>
            {working ? '処理中…' : '必勝手順を検証'}
          </button>
        </section>
        {#if error}<p class="error" role="alert">{error}</p>{/if}
      </div>
    </fieldset>
  </div>
</div>

<style>
  .columns {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-template-rows: auto 1fr;
    align-items: start;
    gap: 16px 32px;
  }
  .editing .rule-settings {
    grid-column: 1 / -1;
  }
  @media (min-width: 768px) {
    .columns:not(.editing) > .page {
      grid-column: 2;
      grid-row: 1 / span 2;
    }
  }
  .options {
    align-items: end;
  }
  .title {
    flex: 1;
    min-width: min(100%, 200px);
  }
  @media (max-width: 767px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>

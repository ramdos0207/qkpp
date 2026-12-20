<script lang="ts">
  import { X } from 'lucide-svelte'
  import { me, online } from '../app'
  import { modified, presetLabel, validateDraft } from '../rules/types'
  import {
    accessOptions,
    clockLabel,
    create,
    roomName,
    solo,
    type Config,
    type Summary,
  } from './api'
  import { useInRoom, type RuleLaunch } from './launch'
  import { seating } from './setup'
  import { soloMode } from './bots'
  import BotSelect from './BotSelect.svelte'
  import RuleDetails from './RuleDetails.svelte'

  export let value: RuleLaunch
  export let rooms: Summary[]
  export let busy: boolean
  export let run: (action: () => Promise<unknown>) => Promise<void>
  export let close: () => void

  const settings = value.settings
  const error = validateDraft(settings)
  const team = !error && seating(settings, 2, [], 0).team
  let mode: 'new' | 'bot' | 'existing' = 'new'
  let access: Config['access'] = 'private'
  let club = ''
  let title = ''
  let seats = team ? 4 : value.seats
  let opponent = 'normal'
  let selected = ''
  $: owned = rooms.filter((r) => r.isHost && !r.tournament)
  $: if (!selected && owned[0]) selected = owned[0].id
  $: target = owned.find((r) => r.id === selected)
  $: disabled = busy || !$online || $me.id !== value.owner || !!error
  $: plan = error ? undefined : seating(settings, seats, [], 0)

  function makeRoom() {
    if (!disabled)
      void run(() =>
        create({ settings, title: title.trim(), access, club: access === 'club' ? club : '' }),
      )
  }
</script>

<section class="panel stack" aria-label="作成したルールで対局">
  <div class="spread">
    <h2>作成したルールで対局</h2>
    <button class="icon" disabled={busy} aria-label="持ち込んだルールを閉じる" on:click={close}>
      <X size={18} />
    </button>
  </div>
  <div>
    {#if value.title && value.title !== presetLabel(settings)}<b>{value.title}</b>{/if}
    {#if error}
      <p class="error">{error}</p>
    {:else}
      <p class="muted">
        {presetLabel(settings)}
      </p>
      <RuleDetails {settings} />
    {/if}
  </div>
  <div class="tabs">
    <button class:active={mode === 'new'} on:click={() => (mode = 'new')}>新しい部屋</button>
    <button class:active={mode === 'bot'} on:click={() => (mode = 'bot')}>botと対局</button>
    <button class:active={mode === 'existing'} on:click={() => (mode = 'existing')}>
      今の待合室
    </button>
  </div>
  {#if mode === 'new'}
    <form class="stack" on:submit|preventDefault={makeRoom}>
      <div class="form-grid">
        <label class="field">
          公開範囲
          <select bind:value={access}>
            {#each accessOptions as [id, label]}
              <option value={id} disabled={id === 'club' && !$me.clubs.length}>{label}</option>
            {/each}
          </select>
        </label>
        {#if access === 'club'}
          <label class="field">
            クラブ
            <select bind:value={club} required>
              <option value="" disabled>所属クラブを選択</option>
              {#each $me.clubs as c}<option value={c.id}>{c.name}</option>{/each}
            </select>
          </label>
        {/if}
        <label class="field">
          部屋名
          <input bind:value={title} maxlength="40" placeholder="未入力ならホスト名を使用" />
        </label>
      </div>
      <small>参加者と観戦者にルールの内容が見えます。部屋名に作成中のタイトルは使いません。</small>
      <div>
        <button class="primary" disabled={disabled || (access === 'club' && !club)}>
          このルールで部屋を作る
        </button>
      </div>
    </form>
  {:else if mode === 'bot'}
    <div class="form-grid">
      <label class="field">
        人数（自分を含む）
        <select bind:value={seats} disabled={!!team}>
          {#each Array(15) as _, i}<option value={i + 2}>{i + 2}人</option>{/each}
        </select>
      </label>
      <label class="field">
        対局するbot
        <BotSelect
          target={settings.preset}
          showRating={!modified(settings)}
          bind:value={opponent}
        />
      </label>
    </div>
    <small>
      招待制・持ち時間なし・{soloMode(
        $me.guest,
        opponent,
        settings,
      )}の実戦です。結果は対局履歴に残ります。
    </small>
    {#if plan?.warning}<p class="warning">{plan.warning}</p>{/if}
    <div>
      <button
        class="primary"
        {disabled}
        on:click={() => run(() => solo(settings, opponent, seats))}
      >
        このルールでbotと対局
      </button>
    </div>
  {:else if owned.length}
    <label class="field">
      自分がホストの待合室
      <select bind:value={selected}>
        {#if !target}<option value={selected} disabled>待合室を選び直してください</option>{/if}
        {#each owned as room, i (room.id)}
          <option value={room.id}>
            {i + 1}. {roomName(room)} ・ {room.seats}人 ・ {clockLabel(room.clock)}
          </option>
        {/each}
      </select>
    </label>
    <small>
      ルールだけを入れ替えて設定画面を開きます。「設定を保存」を押すまで待合室に反映されません。
    </small>
    <div>
      <button
        class="primary"
        disabled={disabled || !target}
        on:click={() => target && useInRoom(target.id, value)}
      >
        待合室で設定を確認
      </button>
    </div>
  {:else}
    <p class="muted">自分がホストの待合室がありません。「新しい部屋」から作成できます。</p>
  {/if}
  <small class="muted">このロビーを離れると、ここに持ち込んだコピーは消えます。</small>
</section>

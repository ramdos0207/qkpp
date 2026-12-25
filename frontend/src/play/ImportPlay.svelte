<script lang="ts">
  import { untrack } from 'svelte'
  import { X } from '@lucide/svelte'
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
  import { soloLabel } from './bots'
  import BotSelect from './BotSelect.svelte'
  import RuleDetails from './RuleDetails.svelte'

  interface Props {
    value: RuleLaunch
    rooms: Summary[]
    busy: boolean
    run: (action: () => Promise<unknown>) => Promise<void>
    close: () => void
  }

  let { value, rooms, busy, run, close }: Props = $props()

  const settings = $derived(value.settings)
  const error = $derived(validateDraft(settings))
  let mode: 'new' | 'bot' | 'existing' = $state('new')
  let access: Config['access'] = $state('private')
  let club = $state('')
  let title = $state('')
  let seats = $state(untrack(() => value.seats))
  let opponent = $state('normal')
  let selected = $state('')
  const owned = $derived(rooms.filter((r) => r.isHost && !r.tournament))
  $effect(() => {
    if (!selected && owned[0]) selected = owned[0].id
  })
  const target = $derived(owned.find((r) => r.id === selected))
  const disabled = $derived(busy || !$online || $me.id !== value.owner || !!error)
  const plan = $derived(error ? undefined : seating(settings, seats))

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
    <button class="icon" disabled={busy} aria-label="持ち込んだルールを閉じる" onclick={close}>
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
    <button class:active={mode === 'new'} onclick={() => (mode = 'new')}>新しい部屋</button>
    <button class:active={mode === 'bot'} onclick={() => (mode = 'bot')}>botと対局</button>
    <button class:active={mode === 'existing'} onclick={() => (mode = 'existing')}>
      今の待合室
    </button>
  </div>
  {#if mode === 'new'}
    <form
      class="stack"
      onsubmit={(event) => {
        event.preventDefault()
        makeRoom()
      }}
    >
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
      <div>
        <button class="primary" disabled={disabled || (access === 'club' && !club)}>
          部屋を作る
        </button>
      </div>
    </form>
  {:else if mode === 'bot'}
    <div class="form-grid">
      <label class="field">
        人数（自分を含む）
        <select bind:value={seats}>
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
    <small class="muted">{soloLabel($me.guest, opponent, settings)}</small>
    {#if plan?.warning}<p class="warning">{plan.warning}</p>{/if}
    <div>
      <button class="primary" {disabled} onclick={() => run(() => solo(settings, opponent, seats))}>
        対局開始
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
    <div>
      <button
        class="primary"
        disabled={disabled || !target}
        onclick={() => target && useInRoom(target.id, value)}
      >
        待合室で設定を確認
      </button>
    </div>
  {:else}
    <p class="muted">自分がホストの待合室がありません。</p>
  {/if}
</section>

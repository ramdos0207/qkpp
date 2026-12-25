<script lang="ts">
  import { me } from '../app'
  import { hasRule, openHandsLabel } from '../rules/types'
  import { accessOptions, type Config, type Player } from './api'
  import ClockPicker from './ClockPicker.svelte'

  interface Props {
    draft: Config
    seats: Player[]
    host: string
    canRank: boolean
    custom: boolean
    tournament?: boolean
  }

  let { draft = $bindable(), seats, host, canRank, custom, tournament = false }: Props = $props()

  const friendsOnly = $derived(
    !$me.guest &&
      seats.every((p) => p.level || p.uid === host || $me.friends.some((f) => f.id === p.uid)),
  )
</script>

<div class="columns">
  <section class="stack">
    <h3>参加と公開</h3>
    <label class="field">
      部屋名
      <input
        bind:value={draft.title}
        maxlength="40"
        placeholder={tournament ? '未入力なら大会名を使用' : '未入力ならホスト名を使用'}
      />
    </label>
    <div class="pair">
      <label class="field">
        公開範囲
        <select bind:value={draft.access}>
          {#each accessOptions as [id, name]}
            <option value={id} disabled={id === 'club' && !$me.clubs.length}>{name}</option>
          {/each}
        </select>
      </label>
      {#if !tournament}<label class="field">
          定員
          <select bind:value={draft.capacity}>
            <option value={0}>最大16人</option>
            {#each Array(15) as _, i}
              <option value={i + 2} disabled={i + 2 < seats.length}>{i + 2}人</option>
            {/each}
          </select>
        </label>{/if}
    </div>
    {#if draft.access === 'club'}
      <label class="field">
        クラブ
        <select bind:value={draft.club} required>
          <option value="" disabled>所属クラブを選択</option>
          {#if tournament && draft.club && !$me.clubs.some((c) => c.id === draft.club)}<option
              value={draft.club}
            >
              設定済みのクラブ
            </option>{/if}
          {#each $me.clubs as c}<option value={c.id}>{c.name}</option>{/each}
        </select>
      </label>
    {/if}
    <div>
      <label class="check">
        <input type="checkbox" bind:checked={draft.spectatorHands} />{tournament
          ? '全卓で'
          : ''}観戦者に手札を公開
      </label>
      {#if !custom && draft.settings.openHands}
        <small class="warning">
          {openHandsLabel}では、この設定にかかわらず全員に手札を公開します。
        </small>
      {:else if draft.spectatorHands}
        {#if draft.access === 'public'}
          <small class="warning">
            公開卓ではゲストも全員の手札を見られます。観戦者を限定するには公開範囲を変更してください。
          </small>
        {:else}
          <small class="muted">対局者の画面やレートの扱いは変わりません。</small>
        {/if}
      {/if}
    </div>
  </section>
  <section class="stack">
    <h3>対局の進行</h3>
    <label class="field">
      {!custom && hasRule(draft.settings, 'diamondStart') ? 'ダイヤの3がないときの先手' : '先手'}
      <select bind:value={draft.first}>
        <option value={null}>ランダム</option>
        {#if tournament}<option value={0}>第1席</option><option value={1}>第2席</option>{/if}
        {#each seats as p, i}<option value={i}>{i + 1}. {p.name}</option>{/each}
      </select>
    </label>
    <ClockPicker
      bind:clock={draft.clock}
      guest={$me.guest}
      {friendsOnly}
      {tournament}
      ranked={canRank && draft.ranked}
    />
    <div>
      <label class="check">
        <input
          type="checkbox"
          disabled={!canRank}
          checked={canRank && draft.ranked}
          onchange={(e) => (draft.ranked = e.currentTarget.checked)}
        />レート戦
      </label>
      {#if !canRank}
        <small class="muted">
          {#if custom}自作・公開プリセットは非レート戦です。
          {:else if seats.some((p) => p.guest)}レート戦には全員の登録が必要です。
          {:else if seats.some((p) => p.botKind === 'custom' || p.botKind === 'published')}レート戦には公式botだけが参加できます。
          {:else}レート戦にするには公式の設定に戻してください。{/if}
        </small>
      {/if}
    </div>
  </section>
</div>

<style>
  .columns {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 32px;
  }
  .pair {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(8.5rem, 100%), 1fr));
    gap: 12px;
    align-items: end;
  }
  h3 {
    font-size: var(--lg);
  }
  small {
    display: block;
  }
  @media (max-width: 767px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
      gap: 24px;
    }
  }
</style>

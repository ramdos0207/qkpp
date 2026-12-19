<script lang="ts">
  import { features } from '../features'
  import { me, go } from '../app'
  import { mutate } from '../query'
  import { modes, type TeamSize } from './model'
  import { presets, type Preset } from '../rules/types'
  let name = '',
    about = '',
    venue = '',
    club = ''
  let mode: keyof typeof modes = 'knockout'
  let preset: Preset = 'standard'
  let teamSize: TeamSize = 1
  let rounds = 4
  let onsite = false
  let spectatorHands = false
  let saving = false
  let start = new Date(Date.now() + 3600000 - new Date().getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 16)
  async function submit() {
    if (saving) return
    saving = true
    const result = await mutate('events.create', {
      name,
      about,
      venue: onsite ? venue : '',
      mode,
      rounds: mode === 'swiss' ? rounds : 4,
      preset,
      onsite,
      spectatorHands: !onsite && spectatorHands,
      teamSize,
      club: teamSize === 1 ? club : '',
      start: new Date(start).getTime(),
    })
    saving = false
    if (result) go('/events/' + result.id)
  }
</script>

<form class="page create" on:submit|preventDefault={submit}>
  <label class="field">大会名<input required maxlength="48" bind:value={name} /></label>
  <div class="form-grid">
    <label class="field">
      開催日時<input type="datetime-local" required bind:value={start} />
    </label>
    <label class="field">
      会場<select bind:value={onsite}>
        <option value={false}>オンライン</option><option value={true}>対面</option>
      </select>
    </label>
    {#if onsite}<label class="field">
        会場名<input maxlength="80" required bind:value={venue} />
      </label>{/if}
  </div>
  <div class="form-grid">
    {#if features.clubs}<label class="field">
        参加単位<select bind:value={teamSize}>
          <option value={1}>個人戦</option>
          <option value={3}>クラブ団体戦（3人制）</option>
          <option value={5}>クラブ団体戦（5人制）</option>
        </select>
      </label>
      {#if teamSize === 1}
        <label class="field">
          参加条件<select bind:value={club}>
            <option value="">すべての登録者</option>
            {#each $me.clubs as c}<option value={c.id}>{c.name}のメンバーのみ</option>{/each}
          </select>
        </label>
      {/if}{/if}
    <label class="field">
      ルール<select bind:value={preset}>
        {#each Object.entries(presets) as [k, v]}<option value={k}>{v}</option>{/each}
      </select>
    </label>
  </div>
  {#if !onsite}
    <label class="check">
      <input type="checkbox" bind:checked={spectatorHands} />全卓で観戦者に手札を公開
    </label>
  {/if}
  {#if teamSize > 1}
    <section class="panel stack">
      <h2>{teamSize === 3 ? '先鋒・中堅・大将' : '先鋒・次鋒・中堅・副将・大将'}</h2>
      <p>
        各クラブの管理者が選手{teamSize}人を登録します。出場順は大会開始時に固定します。同じ役割の選手同士で対局し、{teamSize ===
        3
          ? 2
          : 3}勝したクラブが勝利します。
      </p>
    </section>
  {/if}
  <div class="form-grid">
    <label class="field">
      対戦形式<select bind:value={mode}>
        {#each Object.entries(modes) as [k, v]}<option value={k}>{v}</option>{/each}
      </select>
    </label>
    {#if mode === 'swiss'}<label class="field">
        回戦数<input type="number" min="1" max="32" required bind:value={rounds} />
      </label>{/if}
  </div>
  <small class="muted">
    {mode === 'swiss'
      ? '勝数が近い相手と対戦します。回戦数は総当たりに必要な回戦数が上限です。'
      : mode === 'league'
        ? 'すべての相手と1回ずつ対戦します。'
        : '勝ち上がり式です。参加数に応じて初戦に不戦勝を設けます。'}
  </small>
  <label class="field">
    大会の説明<textarea
      bind:value={about}
      maxlength="1000"
      rows="5"
      placeholder="進行方法や参加者への連絡"></textarea>
  </label>
  <small class="muted">
    公開と同時に受付を始めます。主催者が大会ページで開始すると組み合わせが決まります。
  </small>
  <div><button class="primary" disabled={saving}>大会を公開</button></div>
</form>

<style>
  .create {
    max-width: 800px;
  }
</style>

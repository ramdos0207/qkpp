<script lang="ts">
  import { untrack } from 'svelte'
  import { me, go, toast } from '../app'
  import { mutate } from '../query'
  import { modes, type TeamSize, type EventDetail } from './model'
  import { presets, preset, modified, validateDraft, type Preset } from '../rules/types'
  import Rules from '../rules/Rules.svelte'
  import PresetPicker from '../play/PresetPicker.svelte'
  import TemplatePicker from '../play/TemplatePicker.svelte'
  import RoomFields from '../play/RoomFields.svelte'
  import { resolvePreset, roomError, type CustomPreset } from '../play/roomConfig'
  import type { Config } from '../play/api'

  let { event, close }: { event?: EventDetail; close?: () => void } = $props()
  const initial = untrack(() => event)
  let name = $state(initial?.name ?? ''),
    about = $state(initial?.about ?? ''),
    venue = $state(initial?.venue ?? ''),
    club = $state(initial?.club ?? '')
  let mode: keyof typeof modes = $state(initial?.mode ?? 'knockout')
  let teamSize: TeamSize = $state(initial?.teamSize ?? 1)
  let rounds = $state(initial?.rounds ?? 4)
  let target = $state(initial?.target ?? 1)
  let onsite = $state(initial?.onsite ?? false)
  let saving = $state(false)
  let editor = $state<'rules' | 'custom' | 'templates'>()
  const reset = $derived(event && event.entries > 0 && event.teamSize !== teamSize)
  let custom = $state<CustomPreset | undefined>(
    initial?.customName ? { source: 'current', name: initial.customName } : undefined,
  )
  let draft = $state<Config>(
    initial
      ? $state.snapshot(initial.config)
      : {
          title: '',
          capacity: 2,
          ranked: true,
          access: 'public',
          club: '',
          first: null,
          spectatorHands: false,
          settings: preset(),
          clock: { mode: 'perTurn', seconds: 60, increment: 5 },
        },
  )
  const canRank = $derived(!custom && !modified(draft.settings))
  const date = new Date(initial?.start ?? Date.now() + 3600000)
  let start = $state(
    new Date(date.getTime() - date.getTimezoneOffset() * 60000).toISOString().slice(0, 16),
  )
  const error = $derived(
    (!custom && validateDraft(draft.settings)) || (!onsite && roomError(draft, 2)),
  )
  async function submit() {
    if (saving || error) return
    if (
      reset &&
      !confirm(
        '参加単位を変更すると全員の参加登録・チェックインと出場順が取り消されます。変更しますか？',
      )
    )
      return
    const resetEntries = reset ? event?.entrants.map((entry) => entry.user.id) : undefined
    saving = true
    try {
      const config = $state.snapshot(draft)
      config.ranked = canRank && draft.ranked
      const { data } = await resolvePreset(custom)
      const result = await mutate(
        initial ? 'events.update' : 'events.create',
        {
          id: initial?.id,
          version: initial?.version,
          resetEntries,
          name,
          about,
          venue: onsite ? venue : '',
          mode,
          rounds: mode === 'swiss' ? rounds : 4,
          target,
          onsite,
          teamSize,
          club: teamSize === 1 ? club : '',
          start: new Date(start).getTime(),
          preset: config.settings.preset,
          config,
          ...data,
        },
        initial ? '大会の設定を保存しました。' : '',
      )
      if (result) {
        if (close) close()
        else go('/events/' + result.id)
      }
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      saving = false
    }
  }
</script>

<div class="create page">
  <form
    id="event-settings"
    class="page"
    onsubmit={(e) => {
      e.preventDefault()
      submit()
    }}
  >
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
      <label class="field">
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
            {#if club && !$me.clubs.some((c) => c.id === club)}<option value={club}>
                設定済みのクラブ
              </option>{/if}
            {#each $me.clubs as c}<option value={c.id}>{c.name}のメンバーのみ</option>{/each}
          </select>
        </label>
      {/if}
      <label class="field">
        先取本数<input type="number" min="1" max="99" required bind:value={target} />
      </label>
    </div>
    {#if event?.entries}<small class="muted">
        {#if reset}<strong class="warning">
            参加単位を変更すると全員の参加登録と出場順が取り消されます。
          </strong>
        {:else}日程や対戦条件を変更すると再チェックインが必要です。{/if}
      </small>{/if}
    {#if teamSize > 1}
      <small class="muted">
        各クラブの管理者が{teamSize === 3
          ? '先鋒・中堅・大将'
          : '先鋒・次鋒・中堅・副将・大将'}を登録し、大会開始時に出場順を固定します。
      </small>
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
    {#if mode === 'swiss'}
      <small class="muted">回戦数は総当たりに必要な回戦数が上限です。</small>
    {/if}
    <label class="field">
      大会の説明<textarea
        bind:value={about}
        maxlength="1000"
        rows="5"
        placeholder="進行方法や参加者への連絡"></textarea>
    </label>
  </form>
  <section class="stack">
    <h2>全卓共通のルール</h2>
    <div class="row">
      {#if custom}<strong>{custom.name}</strong>{/if}
      <label class="field">
        {custom ? '公式に切り替え' : 'ルール'}
        <select
          value={custom ? '' : draft.settings.preset}
          onchange={(e) => {
            custom = undefined
            draft.settings = preset(e.currentTarget.value as Preset)
            editor = undefined
          }}
        >
          {#if custom}<option value="" disabled>公式に切り替え</option>{/if}
          {#each Object.entries(presets) as [k, v]}<option value={k}>{v}</option>{/each}
        </select>
      </label>
      {#if !custom}<button
          aria-expanded={editor === 'rules'}
          onclick={() => (editor = editor === 'rules' ? undefined : 'rules')}
        >
          ルールを調整
        </button>{/if}
      <button
        aria-expanded={editor === 'custom'}
        onclick={() => (editor = editor === 'custom' ? undefined : 'custom')}
      >
        自作・公開から選ぶ
      </button>
      <button
        aria-expanded={editor === 'templates'}
        onclick={() => (editor = editor === 'templates' ? undefined : 'templates')}
      >
        テンプレートから選ぶ
      </button>
    </div>
    {#if editor === 'templates'}
      <TemplatePicker
        disabled={saving}
        loadRules={(t) => {
          draft.settings = $state.snapshot(t.config.settings)
          custom = t.eventBundle
            ? { source: 'template', name: t.eventBundle.preset.name, id: t.id, template: t.name }
            : undefined
          editor = undefined
        }}
      />
    {:else if editor === 'custom'}
      <PresetPicker
        choose={(choice) => {
          custom = choice
          draft.settings = preset()
          editor = undefined
        }}
      />
    {:else if editor === 'rules' && !custom}
      <Rules bind:config={draft.settings} />
    {:else if !custom && modified(draft.settings)}
      <small class="accent">公式の設定から変更あり</small>
    {/if}
    {#if !onsite}
      <RoomFields bind:draft seats={[]} host={$me.id} {canRank} custom={!!custom} tournament />
    {/if}
  </section>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if initial && initial.version !== event?.version}<p role="alert" class="error">
      設定が変更されました。閉じて開き直してください。
    </p>{/if}
  <div class="row">
    <button
      class="primary"
      form="event-settings"
      disabled={saving || !!error || initial?.version !== event?.version}
    >
      {initial ? '設定を保存' : '大会を公開'}
    </button>
    {#if close}<button disabled={saving} onclick={close}>キャンセル</button>{/if}
  </div>
</div>

<style>
  .create {
    max-width: 800px;
  }
  .row {
    align-items: end;
  }
</style>

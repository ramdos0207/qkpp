<script lang="ts">
  import {
    prefs,
    me,
    ready,
    defaults,
    type Preferences,
    type Me,
    normalize,
    call,
    toast,
    remember,
    sound,
    ink,
  } from './app'
  import { onDestroy } from 'svelte'
  import Card from './Card.svelte'
  let initial = { ...$prefs }
  let form: Preferences = { ...initial }
  let loaded = false
  let saving = false
  let error = ''
  const options = [
    ['controls', '操作'],
    ['display', '表示'],
    ['sound', '音'],
    ['notices', '通知'],
    ['a11y', 'アクセシビリティ'],
  ] as const
  let panel: string = options[0][0]
  const keys = [
    ['playKey', '出す'],
    ['passKey', 'パス'],
    ['drawKey', '引く'],
  ] as const
  const checks = [
    ['confirmPlay', '出す前に確認する'],
    ['confirmPass', 'パスの前に確認する'],
    ['autoPass', '手札が場の枚数に足りない場合に自動パス'],
    ['smartHints', '場に必要な札の枚数を表示する'],
  ] as const
  const notices = [
    ['turn', '対局の手番'],
    ['async', '通信対局の手番'],
    ['invite', '対局の招待'],
    ['event', '大会の開始・呼び出し'],
    ['follow', 'フォロー・フレンド'],
  ] as const
  const colors = [
    ['accent', 'プライマリカラー'],
    ['tertiary', '目印の色'],
  ] as const
  const swatches = ['#047d2a', '#16624d', '#0c5696', '#573f85', '#a12e40', '#262b29']
  let owner = ''
  function sync(user: Me) {
    if (!loaded || user.id !== owner) {
      loaded = true
      owner = user.id
      initial = { ...$prefs }
      form = { ...initial }
      return
    }
    if (user.guest || saving) return
    const incoming = normalize(user.prefs ?? {})
    if (JSON.stringify(incoming) === JSON.stringify(initial)) return
    // Preserve only this tab's pending changes. Unedited controls follow the
    // saved account settings even if another device changed them while open.
    const merged = { ...incoming }
    let pending = false
    for (const key of Object.keys(initial) as (keyof Preferences)[]) {
      if (form[key] !== initial[key]) {
        Object.assign(merged, { [key]: form[key] })
        pending = true
      }
    }
    initial = incoming
    form = merged
    if (pending) toast('別の端末で設定が変わりました。編集中の項目はそのままです。')
  }
  $: if ($ready) sync($me)
  $: if (loaded) prefs.set(normalize(form))
  $: changed = JSON.stringify(initial) !== JSON.stringify(form)
  onDestroy(() => {
    if (loaded) prefs.set(initial)
  })
  function shortcut(e: KeyboardEvent, k: (typeof keys)[number][0]) {
    if (e.key === 'Tab' || e.key === 'Shift') return
    e.preventDefault()
    if (!e.isComposing && (e.key === 'Enter' || /^[a-z]$/i.test(e.key))) {
      form[k] = e.key === 'Enter' ? e.key : e.key.toLowerCase()
      error = ''
    } else error = 'ショートカットは英字または Enter を指定してください。'
  }
  async function desktop() {
    if (!form.desktop) return
    if (!('Notification' in window) || (await Notification.requestPermission()) !== 'granted') {
      form.desktop = false
      toast('通知を許可できませんでした。ブラウザの通知設定を確認してください。', true)
    }
  }
  async function save() {
    if (form.keys && new Set(keys.map(([key]) => form[key])).size !== keys.length) {
      panel = 'controls'
      error = 'キーが重複しています。操作ごとに別のキーを選んでください。'
      return
    }
    error = ''
    saving = true
    const value = normalize(form)
    try {
      if ($me.guest) remember('prefs', value)
      else {
        await call('prefs.save', value)
        me.update((user) => ({ ...user, prefs: value }))
      }
      form = { ...value }
      initial = value
      toast('設定を保存しました。')
    } catch (e) {
      error = (e as Error).message
    } finally {
      saving = false
    }
  }
</script>

<div class="page">
  <div class="spread">
    <h1>環境設定</h1>
    <a href={$me.guest ? '#/user/login' : '#/user/settings'}>アカウント設定</a>
  </div>
  <div class="tabs">
    {#each options as [key, label]}<button
        class:active={panel === key}
        on:click={() => (panel = key)}
      >
        {label}
      </button>{/each}
  </div>
  <div class="layout">
    <div class="page">
      {#if panel === 'controls'}
        <label class="spread">
          <b>札の並べ替え</b>
          <select bind:value={form.sort}>
            <option value="asc">小さい順</option><option value="desc">大きい順</option><option
              value="suit"
            >
              スート順
            </option><option value="manual">手動</option>
          </select>
        </label>
        <div class="stack">
          {#each checks as [key, label]}<label class="check">
              <input type="checkbox" bind:checked={form[key]} />{label}
            </label>{/each}
          {#if form.confirmPass && form.autoPass}<small class="warning">
              確認を優先するため、自動パスは無効です。
            </small>{/if}
        </div>
        <fieldset class="stack">
          <legend>キーボード</legend>
          <label class="check">
            <input type="checkbox" bind:checked={form.keys} />キー操作を使う
          </label>
          {#if form.keys}
            <small class="muted">欄を選んで使いたい英字キーか Enter を押してください。</small>
            <div class="keylist">
              {#each keys as [key, label]}
                <label class="field">
                  {label}
                  <input readonly value={form[key]} on:keydown={(e) => shortcut(e, key)} />
                </label>
              {/each}
            </div>
          {/if}
        </fieldset>
      {:else if panel === 'display'}
        <label class="spread">
          <b>テーマ</b>
          <select bind:value={form.theme}>
            <option value="light">ライト</option><option value="dark">ダーク</option><option
              value="system"
            >
              端末に合わせる
            </option>
          </select>
        </label>
        <label class="spread">
          <b>札の表記</b><select bind:value={form.notation}>
            <option value="letters">A / T / J / Q / K</option><option value="numbers">
              1 / 10 / 11 / 12 / 13
            </option>
          </select>
        </label>
        <label class="field">
          手札の大きさ　{form.cardSize}%<input
            type="range"
            min="80"
            max="140"
            step="10"
            bind:value={form.cardSize}
          />
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={form.decimal} />n進数の対局で10進数を併記する
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={form.liveClock} />対局中に持ち時間を表示する
        </label>
        <hr />
        {#each colors as [key, label]}
          <div class="spread">
            <b>{label}</b>
            <div class="row">
              <input type="color" aria-label={label} bind:value={form[key]} />
              <output class="num">{form[key]}</output>
              <button on:click={() => (form[key] = defaults[key])}>戻す</button>
            </div>
          </div>
          {#if key === 'accent'}
            <div class="row">
              {#each swatches as color}
                <button
                  class="swatch"
                  title={color}
                  aria-label={color}
                  style:background={color}
                  style:color={ink(color)}
                  on:click={() => (form.accent = color)}
                >
                  {form.accent === color ? '選択' : ''}
                </button>
              {/each}
            </div>
          {/if}
        {/each}
      {:else if panel === 'sound'}
        <label class="field">
          効果音　{form.volume}%<input type="range" min="0" max="100" bind:value={form.volume} />
        </label>
        <div class="row">
          <button on:click={() => sound('turn')}>手番の音</button><button
            on:click={() => sound('card')}
          >
            札の音
          </button><button on:click={() => sound('win')}>勝利の音</button>
        </div>
        <label class="field">
          BGM　{form.music}%<input type="range" min="0" max="100" bind:value={form.music} />
        </label>
        <small class="muted">
          音量を0にすると消音します。BGMはページを開いている間に流れます。
        </small>
      {:else if panel === 'notices'}
        <fieldset class="stack">
          <legend>新しい通知を画面に表示する</legend>
          {#each notices as [key, label]}<label class="check">
              <input type="checkbox" bind:checked={form[key]} />{label}
            </label>{/each}
        </fieldset>
        <hr />
        <label class="check">
          <input
            type="checkbox"
            bind:checked={form.desktop}
            on:change={() => queueMicrotask(desktop)}
          />ブラウザ通知を使う
        </label>
        <small class="muted">
          別のタブを見ているときにお知らせします。ブラウザごとに通知の許可が必要です。
        </small>
      {:else}
        <label class="field">
          文字の大きさ　{form.textSize}%<input
            type="range"
            min="90"
            max="140"
            step="10"
            bind:value={form.textSize}
          />
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={form.fourColor} />スートを4色にする
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={form.motion} />アニメーションを使う
        </label>
      {/if}
    </div>
    <aside class="stack panel">
      <h2>表示例</h2>
      <div class="row">
        {#each ['Qs', 'Kh', '7d', 'Tc'] as card}<Card
            {card}
            size={Math.round((48 * form.cardSize) / 100)}
          />{/each}
      </div>
      <div>
        <h2 class="num accent">1213</h2>
        <p>QとKで作れる素数です。</p>
      </div>
      <div class="row">
        <span class="example">出す</span><span class="example marker">手番</span>
      </div>
    </aside>
  </div>
  <hr />
  {#if error}<p role="alert" class="error">{error}</p>{/if}
  <div class="spread">
    <div class="row">
      <button class="primary" disabled={!changed || saving} on:click={save}>設定を保存</button>
      <button
        disabled={!changed || saving}
        on:click={() => {
          form = { ...initial }
          error = ''
        }}
      >
        取り消す
      </button>
      <button on:click={() => (form = { ...defaults })}>初期値に戻す</button>
    </div>
    <small class="muted">
      {$me.guest ? 'この端末に保存します。' : '登録したアカウントで共有します。'}{changed
        ? '（未保存）'
        : ''}
    </small>
  </div>
</div>

<style>
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1.8fr) minmax(288px, 1fr);
    gap: 48px;
    align-items: start;
  }
  select {
    width: auto;
  }
  .keylist {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
  }
  .swatch {
    width: 56px;
    min-height: 44px;
    border: none;
    font-size: var(--xs);
    padding: 0;
  }
  .example {
    border-radius: var(--radius);
    display: inline-block;
    padding: 8px 16px;
    font-weight: 700;
    color: var(--on-accent);
    background: var(--accent-fill);
  }
  .marker {
    color: var(--on-tertiary);
    background: var(--tertiary);
  }
  @media (max-width: 767px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
      gap: 24px;
    }
  }
</style>

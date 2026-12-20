<script lang="ts">
  import { noticeEnabled } from './features'
  import {
    prefs,
    me,
    route,
    ready,
    defaults,
    type Preferences,
    type Me,
    normalize,
    validShortcut,
    call,
    toast,
    remember,
    sound,
    ink,
  } from './app'
  import { onDestroy } from 'svelte'
  import { levels } from './play/api'
  import Card from './Card.svelte'
  import Updates from './Updates.svelte'
  import HomeSettings from './HomeSettings.svelte'
  import { selectedLinks } from './destinations'
  let initial = { ...$prefs }
  let form: Preferences = { ...initial }
  let loaded = false
  let saving = false
  let error = ''
  const options = [
    ['controls', '操作'],
    ['display', '表示'],
    ['home', 'ホーム'],
    ['sound', '音'],
    ['notices', '通知'],
    ['a11y', 'アクセシビリティ'],
    ['backup', '書き出し・読み込み'],
  ] as const
  let panel: string = options.find(([key]) => key === $route[1])?.[0] || options[0][0]
  $: panel = options.find(([key]) => key === $route[1])?.[0] || options[0][0]
  $: preview = panel === 'display' || panel === 'a11y'
  const keys = [
    ['playKey', '出す'],
    ['passKey', 'パス'],
    ['drawKey', '引く'],
  ] as const
  const checks = [
    ['dragSort', 'ドラッグで手札を並べ替える'],
    ['confirmPlay', '出す前に確認する'],
    ['confirmPass', 'パスの前に確認する'],
    ['smartHints', '場に必要な札の枚数を表示する'],
  ] as const
  const notices = (
    [
      ['turn', '対局の手番'],
      ['async', '通信対局の手番'],
      ['invite', '対局の招待'],
      ['event', '大会の開始・呼び出し'],
      ['follow', 'フォロー・フレンド'],
      ['club', 'クラブの参加申請・承認'],
    ] as const
  ).filter(([key]) => noticeEnabled(key))
  const colors = [
    ['accent', '基本色'],
    ['tertiary', '強調色'],
  ] as const
  const swatches = ['#047d2a', '#16624d', '#0c5696', '#573f85', '#a12e40', '#262b29']
  let owner = ''
  let active = true
  function mergeDraft(base: Preferences, draft: Preferences, incoming: Preferences) {
    const merged = { ...incoming }
    for (const key of Object.keys(base) as (keyof Preferences)[]) {
      if (draft[key] !== base[key]) Object.assign(merged, { [key]: draft[key] })
    }
    return merged
  }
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
    const merged = mergeDraft(initial, form, incoming)
    const pending = JSON.stringify(merged) !== JSON.stringify(incoming)
    initial = incoming
    form = merged
    if (pending) toast('別の端末で設定が変わりました。編集中の項目はそのままです。')
  }
  $: if ($ready) sync($me)
  $: if (loaded) prefs.set(normalize(form))
  $: changed = JSON.stringify(initial) !== JSON.stringify(form)
  onDestroy(() => {
    active = false
    if (loaded && $me.id === owner) prefs.set(initial)
  })
  function shortcut(e: KeyboardEvent, k: (typeof keys)[number][0]) {
    if (e.key === 'Tab' || e.key === 'Shift') return
    e.preventDefault()
    if (!e.isComposing && !e.ctrlKey && !e.metaKey && !e.altKey && validShortcut(e.key)) {
      form[k] = e.key === 'Enter' ? e.key : e.key.toLowerCase()
      error = ''
    } else
      error = '札と同じキーは使えません。A・T・J・Q・K・X以外の英字か Enter を指定してください。'
  }
  async function desktop() {
    if (!form.desktop) return
    if (!('Notification' in window) || (await Notification.requestPermission()) !== 'granted') {
      form.desktop = false
      toast('通知を許可できませんでした。ブラウザの通知設定を確認してください。', true)
    }
  }
  function exportFile() {
    const data = JSON.stringify({ app: 'QK++', version: 1, settings: normalize(form) }, null, 2)
    const url = URL.createObjectURL(new Blob([data], { type: 'application/json' }))
    const link = document.createElement('a')
    link.download = 'qkpp-settings.json'
    link.href = url
    link.click()
    window.setTimeout(() => URL.revokeObjectURL(url), 5000)
  }
  async function importFile(input: HTMLInputElement) {
    const file = input.files?.[0]
    if (!file) return
    input.value = ''
    error = ''
    try {
      if (file.size > 16384) throw Error()
      const data = JSON.parse(await file.text())
      if (
        data.app !== 'QK++' ||
        data.version !== 1 ||
        !data.settings ||
        typeof data.settings !== 'object' ||
        Array.isArray(data.settings)
      )
        throw Error()
      const imported = normalize(data.settings)
      // Permission to display desktop notifications is granted per device.
      imported.desktop = form.desktop && imported.desktop
      form = imported
      toast('設定を読み込みました。内容を確認して保存してください。')
    } catch {
      error = '読み込めませんでした。QK++で書き出した設定ファイルを選んでください。'
    }
  }
  async function save() {
    if (form.quiet && (!form.quietStart || !form.quietEnd)) {
      panel = 'notices'
      error = '通知の休止時間を指定してください。'
      return
    }
    if (form.keys && new Set(keys.map(([key]) => form[key])).size !== keys.length) {
      panel = 'controls'
      error = 'キーが重複しています。操作ごとに別のキーを選んでください。'
      return
    }
    error = ''
    saving = true
    const submitted = { ...form }
    const value = normalize(submitted)
    const identity = $me.id
    try {
      if ($me.guest) {
        if (!remember('prefs', value))
          throw Error(
            '設定を保存できませんでした。端末の空き容量とブラウザの保存権限を確認してください。',
          )
      } else {
        await call('prefs.save', value)
        if ($me.id !== identity) return
        me.update((user) => ({ ...user, prefs: value }))
      }
      if (!active) {
        prefs.set(value)
        return
      }
      // Edits made while the socket was waiting for acknowledgement
      // are a new draft. Only the acknowledged snapshot becomes saved.
      form = mergeDraft(submitted, form, value)
      initial = value
      toast(
        JSON.stringify(form) === JSON.stringify(initial)
          ? '設定を保存しました。'
          : '送信した設定を保存しました。その後の変更は未保存です。',
      )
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
  <div class:layout={panel === 'home' || preview}>
    <div class="page">
      {#if panel === 'home'}
        <HomeSettings bind:form />
      {:else if panel === 'controls'}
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
        <label class="spread">
          <b>卓の表示</b>
          <select bind:value={form.tableDensity}>
            <option value="auto">スマホではコンパクト</option>
            <option value="compact">常にコンパクト</option>
            <option value="regular">常に標準</option>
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
        <label class="check">
          <input type="checkbox" bind:checked={form.hideChat} />チャットを閉じた状態で卓を開く
        </label>
        <label class="spread">
          <b>局後検討で使う知識の範囲</b>
          <select bind:value={form.reviewLevel}>
            {#each levels.slice(1) as label, i}<option value={i + 1}>{label}</option>{/each}
          </select>
        </label>
        <label class="spread">
          <b>局後検討の再生間隔</b>
          <select bind:value={form.replayMs}>
            <option value={750}>0.75秒</option>
            <option value={1500}>1.5秒</option>
            <option value={3000}>3秒</option>
          </select>
        </label>
        <hr />
        {#each colors as [key, label]}
          <div class="spread">
            <label for={key}><b>{label}</b></label>
            <div class="row">
              <input id={key} type="color" bind:value={form[key]} />
              <output class="num">{form[key]}</output>
              <button aria-label={label + 'を戻す'} on:click={() => (form[key] = defaults[key])}>
                戻す
              </button>
            </div>
          </div>
          {#if key === 'accent'}
            <div class="swatches" role="group" aria-label="基本色の候補">
              {#each swatches as color}
                <button
                  class="swatch"
                  title={color}
                  aria-label={color + 'を選択'}
                  aria-pressed={form.accent === color}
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
        <label class="check">
          <input type="checkbox" bind:checked={form.cardSounds} />札を選ぶ音・出す音を鳴らす
        </label>
        <div class="spread">
          <label class="row">
            <b>残り時間の警告</b>
            <select bind:value={form.countdown}>
              <option value={0}>なし</option><option value={5}>5秒前</option>
              <option value={10}>10秒前</option><option value={30}>30秒前</option>
            </select>
          </label>
          <button on:click={() => sound('clock')}>警告音を試す</button>
        </div>
        <label class="check">
          <input
            type="checkbox"
            bind:checked={form.vibrate}
          />誤宣言と残り時間の警告で振動する（対応端末のみ）
        </label>
        <hr />
        <label class="field">
          BGM　{form.music}%<input type="range" min="0" max="100" bind:value={form.music} />
        </label>
        <label class="spread">
          <b>曲</b>
          <select bind:value={form.musicTheme}>
            <option value="study">自習室</option><option value="table">対局室</option>
            <option value="evening">夜空</option>
          </select>
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={form.musicInPlay} />卓でのみBGMを流す
        </label>
        <small class="muted">
          音量を0にすると消音します。BGMは画面を表示している間に流れます。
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
        <fieldset class="stack">
          <legend>おやすみ時間</legend>
          <label class="check">
            <input type="checkbox" bind:checked={form.quiet} />通知の表示・音・振動を休止する
          </label>
          {#if form.quiet}
            <div class="row">
              <label class="field">開始<input type="time" bind:value={form.quietStart} /></label>
              <label class="field">終了<input type="time" bind:value={form.quietEnd} /></label>
            </div>
            <small class="muted">
              端末の時刻で判定します。開始と終了が同じなら終日休止します。通知一覧には記録が残ります。
            </small>
          {/if}
        </fieldset>
      {:else if panel === 'backup'}
        <section class="stack">
          <h2>環境設定の書き出し</h2>
          <p>編集中の設定をJSONファイルで保存します。アカウント情報や対局記録は含みません。</p>
          <div><button on:click={exportFile}>ファイルに書き出す</button></div>
        </section>
        <hr />
        <section class="stack">
          <h2>ファイルから読み込む</h2>
          <label class="field">
            設定ファイル
            <input
              type="file"
              accept=".json,application/json"
              on:change={(event) => importFile(event.currentTarget)}
            />
          </label>
          <p>読み込んだ内容は「設定を保存」を押すと確定します。</p>
        </section>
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
          <input
            type="checkbox"
            bind:checked={form.highContrast}
          />文字と枠線のコントラストを高くする
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={form.motion} />アニメーションを使う
        </label>
      {/if}
    </div>
    {#if panel === 'home'}
      <aside class="stack panel">
        <h2>ホームでの順番</h2>
        {#each selectedLinks(form.homeLinks) as link, i}
          <div class="row"><b class="accent num">{i + 1}</b>{link.name}</div>
        {/each}
        <small>「設定を保存」でホームに反映します。</small>
        <a href="#/">ホームを見る</a>
      </aside>
    {:else if preview}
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
          <span class="example">出す</span><strong class="status-dot">あなたの手番</strong>
        </div>
      </aside>
    {/if}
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
  <Updates settings disabled={changed || saving} />
</div>

<style>
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1.8fr) minmax(288px, 1fr);
    gap: 48px;
    align-items: start;
  }
  .layout > .page,
  fieldset {
    min-width: 0;
  }
  input[type='file'] {
    width: 100%;
    min-width: 0;
  }
  select {
    width: auto;
    max-width: 100%;
  }
  aside {
    position: sticky;
    top: 16px;
  }
  .keylist {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
  }
  .swatches {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 8px;
    max-width: 376px;
  }
  .swatch {
    min-height: 44px;
    border: none;
    font-size: var(--xs);
    padding: 0;
  }
  .example {
    border-radius: var(--radius);
    display: inline-block;
    margin-inline-end: 8px;
    padding: 8px 16px;
    font-weight: 700;
    color: var(--on-accent);
    background: var(--accent-fill);
  }
  @media (max-width: 767px) {
    aside {
      position: static;
    }
    .layout {
      grid-template-columns: minmax(0, 1fr);
      gap: 24px;
    }
  }
</style>

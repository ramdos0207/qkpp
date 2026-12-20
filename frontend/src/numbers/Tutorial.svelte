<script lang="ts">
  import { factorText } from '../rules/expression'
  import { cached, remember, sound, me } from '../app'
  import { soloRoom } from './lesson'
  import { featureDescriptions, type Action } from '../rules/types'
  import { compute } from './compute'
  import { digits, notation, sequence } from './notation'
  import { mark } from './api'
  import LearningTable from './LearningTable.svelte'
  import Tips from './Tips.svelte'

  const lessons = [
    {
      name: '札を出す',
      cards: '87',
      field: '',
      body: '手札を先になくした人が勝ちです。場が空なら好きな枚数で素数を出せます。まずは1枚で素数を出してみましょう。',
      hint: '1と自分自身だけで割り切れる、2以上の数が素数です。7を選びます。',
      goal: '7',
      after: '7は素数です。8は2 × 2 × 2で合成数です。',
    },
    {
      name: '同じ枚数で返す',
      cards: '497',
      field: '83',
      body: '場に数があるときは、同じ枚数でより大きい素数を出します。2枚の札を順に選び、83を超えてください。',
      hint: '9を選んでから7を選ぶと97になります。',
      goal: '97',
      after: '97は2桁で最大の素数です。79も素数ですが、83には勝てません。',
    },
    {
      name: '絵札を使う',
      cards: 'KQ',
      field: '9J',
      body: 'A・T・J・Q・Kは1・10・11・12・13です。場の札は2枚で911。これを超える素数を作ってください。',
      hint: 'Qの後ろにKを置きます。',
      goal: '1213',
      after: 'QKは2枚出しの素数の中で最大です。札の枚数が同じなら、桁数が違っても返せます。',
    },
    {
      name: 'パスする',
      cards: '2J4',
      field: 'K',
      body: 'Kより強い1枚がありません。出せないときや温存したいときはパスができます。',
      hint: '「パス」を選びましょう。',
      goal: 'pass',
      after:
        '最後に出した人以外が全員パスすると場が流れます。パス後でも、場が流れる前に手番が戻れば出せます。',
    },
    {
      name: '1枚引く',
      cards: '4',
      field: '',
      body: '手番ごとに1枚まで山札から引けます。まず1枚引き、手札すべてを出してみましょう。',
      hint: '山札の7を引いて47を作ります。',
      goal: '47',
      after:
        '引いた後にパスしても構いません。誤宣言すると出した札は手元に戻り、出した枚数分の札を引きます。',
    },
    {
      name: 'ジョーカーを宣言する',
      cards: 'X9',
      field: '89',
      body: 'Xは2枚以上のとき、0〜13の1つの値を宣言します。9とXで97を作ってください。',
      hint: '9、Xの順に選び、Xの値を7にします。',
      goal: '97',
      after:
        '数の先頭に0は使えません。Xを1枚で出すと、相手のパスを待たずに場が流れます。手札があれば続けて自分の手番です。ただし、同じ人がXの1枚出しを3回続けると失格です。',
    },
    {
      name: '57で場を流す',
      cards: '537',
      field: '23',
      body: '57は合成数ですが、例外として出せます。5と7を使って場を流してみましょう。',
      hint: '5、7の順に選びます。',
      goal: '57',
      after: featureDescriptions.cut57.name + 'です。続けて3を出せば上がれます。',
    },
    {
      name: '革命を起こす',
      cards: 'A279',
      field: '',
      body: '1729を並べてください。この数も合成数ですが、数の大小を逆転させる革命を起こせます。',
      hint: 'A、7、2、9の順です。',
      goal: '1729',
      after:
        featureDescriptions.revolution1729.name +
        'です。次の1729まで、小さい数ほど強くなります。枚数をそろえる決まりは変わりません。',
    },
    {
      name: '合成数出し',
      cards: '632',
      field: '5',
      body: '6と、6を素因数分解する札を一緒に出します。6を選び、「分解する」の後に2 × 3を作ってください。',
      hint: '6、＝、2、×、3の順に選びます。',
      goal: '6',
      expression: true,
      after: '右辺の札はすぐに流れ、場には6だけが残ります。1枚出しで3枚使い切れました。',
    },
    {
      name: '指数を使う',
      cards: 'A624',
      field: '',
      body: '16 = 2⁴ です。因数は素数に限られますが、指数には合成数を使えます。4枚を使い切ってください。',
      hint: 'A、6、＝、2、指数、4の順です。',
      goal: '16',
      expression: true,
      after: '標準ルールでは、どの出し方で上がっても構いません。',
    },
  ]
  const storage = 'lessons.' + $me.id
  let complete = cached<number[]>(storage, [])
  let index = lessons.findIndex((_, i) => !complete.includes(i))
  if (index < 0) index = 0
  let showHint = false
  let solved = false
  let result: { title: string; cards: string[]; text: string } | undefined
  let drew = false
  let feedback = ''
  let busy = false
  let tab = 'rules'
  $: lesson = lessons[index]
  $: room = soloRoom(lesson.cards + (drew ? '7' : ''), lesson.field, {
    factors: !!lesson.expression,
    draw: lesson.goal === '47',
    drew,
  })
  function choose(i: number) {
    index = i
    showHint = drew = solved = false
    result = undefined
    feedback = ''
  }
  async function act(action: Action) {
    if (action.type === 'draw') {
      drew = true
      feedback = '7を引きました。'
      return
    }
    const before = index
    busy = true
    try {
      let n = ''
      let ok = action.type === 'pass' && lesson.goal === 'pass'
      if (action.type === 'play') {
        const left = sequence(action.cards ?? [])
        let k = 0
        n = digits(left.replaceAll('X', () => String(action.jokers?.[k++] ?? 'X')))
        ok = n === lesson.goal
        if (lesson.expression) {
          const terms = factorText(action.factors, sequence)
          ok =
            ok &&
            !!terms &&
            (await compute<{ valid: boolean }>({ op: 'check', input: left + '=' + terms })).valid
        }
      }
      if (index !== before) return
      if (!ok) {
        feedback = notation(action) + ' では今回の条件を満たしません。' + lesson.hint
        sound('error')
        return
      }
      solved = true
      result = {
        title: 'あなたの手',
        cards: action.cards ?? [],
        text: action.type === 'pass' ? 'パス' : lesson.expression ? digits(notation(action)) : n,
      }
      sound('win')
      if (n) mark(n, 'learn')
      if (!complete.includes(index)) {
        complete = [...complete, index]
        remember(storage, complete)
      }
    } catch (e) {
      feedback = (e as Error).message
    } finally {
      busy = false
    }
  }
</script>

<div class="stack">
  <nav class="tabs" aria-label="学ぶ内容">
    <button class:active={tab === 'rules'} on:click={() => (tab = 'rules')}>ルールを体験</button>
    <button class:active={tab === 'tips'} on:click={() => (tab = 'tips')}>判定のコツ</button>
  </nav>
  {#if tab === 'tips'}
    <Tips />
  {:else}
    <h2>{index + 1}. {lesson.name}</h2>
    <p>{lesson.body}</p>
    {#key index}
      <LearningTable
        {room}
        {busy}
        {act}
        done={solved}
        exercise={{
          pass: lesson.goal === 'pass',
          draw: lesson.goal === '47',
          offline: true,
          feedback: true,
        }}
        quiz={result ?? {
          title: lesson.field ? '場の札　' + lesson.field.length + '枚' : '場は空です',
          cards: Array.from(lesson.field),
          text: lesson.field
            ? digits(lesson.field)
            : lesson.goal === '47' && drew
              ? '47を作る'
              : lesson.goal === '7'
                ? '7と8、素数はどちら？'
                : lesson.name,
        }}
        subtitle={solved
          ? lesson.name + '　完了'
          : lesson.goal === 'pass'
            ? 'この手番はパスできます'
            : ''}
      >
        {#if solved}
          <div class="stack panel">
            <h3 class="accent">正解です。</h3>
            <p>{lesson.after}</p>
            <div class="row">
              {#if index + 1 < lessons.length}
                <button class="primary" on:click={() => choose(index + 1)}>次へ</button>
              {:else}<a class="button primary" href="#/learn/solo">botと対局</a>{/if}
              <button on:click={() => choose(index)}>もう一度</button>
            </div>
          </div>
        {:else}
          {#if feedback}<p role="status">{feedback}</p>{/if}
          <div class="row">
            <button class="link" on:click={() => (showHint = !showHint)}>
              {showHint ? 'ヒントを閉じる' : 'ヒント'}
            </button>
            {#if showHint}<p>{lesson.hint}</p>{/if}
          </div>
        {/if}
        <div class="stack" slot="side">
          <h3>進み具合　{complete.length} / {lessons.length}</h3>
          <div class="list">
            {#each lessons as item, i}
              <button class:current={index === i} on:click={() => choose(i)}>
                <span>{i + 1}. {item.name}</span>{#if complete.includes(i)}<span class="accent">
                    済
                  </span>{/if}
              </button>
            {/each}
          </div>
        </div>
      </LearningTable>
    {/key}
  {/if}
</div>

<style>
  .list {
    display: grid;
  }
  .list button {
    justify-content: space-between;
    gap: 8px;
    text-align: left;
    border: 0;
    border-bottom: 2px solid var(--line);
    border-radius: 0;
    padding: 8px;
  }
  .list button.current {
    background: var(--subtle);
    color: var(--accent);
  }
</style>

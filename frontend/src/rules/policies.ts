// These templates are ordinary editable named rules. Settings provide the
// operands, so the same binary can serve many presets and room overrides.
import type { Param, SystemRule } from './types'

export type PolicyRecipe = {
  name: string
  detail: string
  params: Param[]
  source: string
  sample: string
}
const choice = (key: string, description: string, options: string[], value = 0): Param => ({
  key,
  description,
  options,
  default: value,
  kind: 'choice',
})
const count = (key: string, description: string, value: number, min = 1, max = 54): Param => ({
  key,
  description,
  default: value,
  min,
  max,
  kind: 'integer',
})
function recipe(
  name: string,
  detail: string,
  params: Param[],
  body: string,
  sample = '5',
  extra = '',
): PolicyRecipe {
  const source = [
    '// ' + name,
    '// ' + detail,
    body.includes('arg(') ? 'function arg(i: i32): i32 { return get(28, i) }' : '',
    'export function rule(): i32 { return 0 }',
    'export function policy(): i32 {\n  ' + body.trim() + '\n}',
    extra,
  ]
    .filter(Boolean)
    .join('\n\n')
  return { name, detail, params, source, sample }
}

export const policies: Partial<Record<SystemRule, PolicyRecipe>> = {
  classicGroups: {
    name: '組の条件と札の強さを変える',
    detail:
      '同じ数字の組について、出せる枚数、Xの使い方、札の強さを設定します。合わない札は階段の判定に進みます。',
    params: [
      choice('pairRank', '通常時の強さ（弱い順）', ['3〜K・A・2・X', 'A〜K・X', '2〜K・A・X'], 1),
      count('pairLimit', '同じ数字を出せる上限', 4, 1, 128),
      choice('pairX', '組でのXの扱い', [
        'ほかの数字の代わりに使える',
        'Xだけの組なら使える',
        '1枚出しだけ認める',
      ]),
    ],
    sample: '5s5h',
    source: `// 同じ数字の組。130を返すと、階段を使えるときはその判定に進む。
export function rule(): i32 {
  const n = get(0, 0)
  if (n > param(1)) return 130
  let r = 0, xs = 0
  for (let i = 0; i < n; i++) {
    const card = get(1, i)
    if (card == 14) { xs++; continue }
    if (r && r != card) return 130
    r = card
  }
  if (xs > 0 && ((param(2) == 1 && r) || (param(2) == 2 && n != 1))) return 130
  const start = param(0) == 0 ? 3 : param(0)
  const power = r == 0 ? 13 : (r + 13 - start) % 13
  return 1 | (power << 16)
}`,
  },
  stairs: {
    name: '階段の条件を決める',
    detail:
      '同じスートに限るか、何枚から認めるか、Xで間を埋められるかを決めます。通常時の強さは同じ数字の組とそろえてください。',
    params: [
      choice('pairRank', '通常時の強さ（弱い順）', ['3〜K・A・2・X', 'A〜K・X', '2〜K・A・X']),
      count('stairMin', '最小枚数', 3, 2, 13),
      choice('stairSuit', 'スートの条件', ['同じスートだけ', '同じ色だけ', '混ぜてもよい'], 2),
      count('stairX', '使えるXの上限', 1, 0, 13),
    ],
    sample: '6s7h8c',
    source: `// 同じ数字の組にできなかった手について連続性を判定する。
export function rule(): i32 {
  if ((get(25,0) & 255) != 130) return get(23,0) ? 130 : 0
  const n = get(0,0)
  if (n < param(1) || n > 13 || (get(3,0) && !get(23,0))) return 130
  const first = param(0) == 0 ? 3 : param(0)
  let suit = 0, seen = 0, lo = 13, hi = 0, xs = 0
  for (let i = 0; i < n; i++) {
    const r = get(1,i)
    if (r == 14) { xs++; continue }
    const rank = (r + 13 - first) % 13
    let s = get(2,i)
    if (param(2) == 1) s = s == 2 || s == 3 ? 2 : 1
    if (!suit) suit = s
    if ((param(2) < 2 && s != suit) || (seen & (1 << rank))) return 130
    seen |= 1 << rank
    lo = min(lo, rank)
    hi = max(hi, rank)
  }
  if (!seen || xs > param(3) || hi - lo >= n) return 130
  const low = get(5,0) ? max(0, hi - n + 1) : min(lo, 13 - n)
  return 1 | ((low | 16) << 16)
}`,
  },
  dealAll: recipe(
    '配札を調整する',
    '配札の方法を選びます。増減後の手札は1〜54枚です。全札配りでは追加枚数のハンデは使えません。',
    [
      choice('dealMethod', '配り方', [
        '指定の枚数ずつ',
        '配札の設定に足す',
        '配札の設定から引く',
        '全札を配る',
      ]),
      count('dealCount', '指定する枚数、または増減する枚数', 7),
    ],
    `const n = param(1)
  if (param(0) == 1) return min(54, get(26, 0) + n)
  if (param(0) == 2) return max(1, get(26, 0) - n)
  return param(0) == 3 ? 0 : n`,
  ),
  diamondStart: recipe(
    '先手をずらす',
    '起点から席番号の増える順で数え、最後の席の次は席1に戻ります。ダイヤの3がなければ通常の先手を使います。',
    [
      choice('firstOrigin', '起点', ['ダイヤの3の持ち主', '通常の先手', '席1']),
      count('firstOffset', '何席先から始めるか', 1, 0, 15),
    ],
    `const origin = param(0) == 2 ? 0 : param(0) == 0 && arg(1) >= 0 ? arg(1) : arg(0)
  return (origin + param(1)) % arg(2)`,
    '3d',
  ),
  exchange: recipe(
    '順位別に交換枚数を決める',
    '1位と最下位、2位と下から2位のように組み、上位ほど多く交換できます。奇数人の中央の席は交換しません。',
    [
      count('exchangeTop', '1位と最下位の交換枚数', 3, 0),
      count('exchangeStep', '順位が下がるごとに減らす枚数', 1, 0),
      count('exchangePairs', '上位何組まで交換するか', 3, 1, 32),
    ],
    `if (arg(0) >= min(param(2), arg(1) / 2)) return 0
  return max(0, param(0) - arg(0) * param(1))`,
  ),
  draw: recipe(
    'ドローできる状況を決める',
    '場の状態、手札の上限、山札の残り、革命中かどうかを組み合わせてドローを許可します。引けるのは手番に1枚です。',
    [
      choice(
        'drawField',
        '場の条件',
        ['指定しない', '場が空のときだけ', '場に札があるときだけ'],
        2,
      ),
      count('drawHand', '手札がこの枚数以下のとき', 128, 1, 128),
      count('drawDeck', '引ける残り枚数がこの枚数以上のとき', 1, 1, 4096),
      choice('drawRev', '革命の条件', ['指定しない', '通常時だけ', '革命中だけ']),
    ],
    'return 1',
    '47',
    `export function forbid(): i32 {
  if (param(0) == 1 && get(3, 0) > 0 || param(0) == 2 && get(3, 0) == 0) return 1
  if (get(0, 0) > param(1) || get(18, 0) < param(2)) return 1
  if (param(3) == 1 && get(5, 0) != 0 || param(3) == 2 && get(5, 0) == 0) return 1
  return 0
}`,
  ),
  refill: recipe(
    '配札枚数で補充方法を変える',
    '配札の設定値と境目の枚数を比べて、山札が尽きたときの扱いを切り替えます。',
    [
      count('refillThreshold', '境目の枚数', 7),
      choice('refillShort', '設定が境目以下', ['補充しない', '古い順', 'シャッフル']),
      choice('refillLong', '設定が境目より多い', ['補充しない', '古い順', 'シャッフル'], 2),
    ],
    'return get(26, 0) <= param(0) ? param(1) : param(2)',
  ),
  passLock: recipe(
    'パス後の復帰を選ぶ',
    '同じルールを使ったまま、パスした人が再び札を出せるタイミングを部屋ごとに決めます。',
    [choice('passReturn', 'パスの後', ['次の手番から出せる', '場が流れるまで休む'], 1)],
    'return param(0)',
  ),
  exchangeOrder: recipe(
    '交換する札の優先順位を決める',
    '前局の上位者へ渡したい札を弱い順に書きます。リストの札はほかの札より強く扱い、同じ札が複数ある場合は最初の位置を使います。',
    [
      {
        key: 'tradePriority',
        description: '優先する札（弱い順）',
        kind: 'list',
        default: 0,
        list: '2,3,5,7,J,K,X',
      },
      choice('tradeRest', 'それ以外の強さ', ['数字順', '大富豪の順（3が最弱）', '数字の逆順']),
    ],
    `const r = arg(0)
  for (let i=0; i < param(0); i++) {
    if (card(0, i) == r) return 16 + i
  }
  if (param(1) == 1) return r == 14 ? 13 : (r + 10) % 13
  return param(1) == 2 ? 14 - r : r`,
    '2',
  ),
  give: recipe(
    '渡す相手を決める',
    '手番に1回、指定した相手に札を渡せます。手札は2枚以上必要です。1人飛ばしで自分に戻る場合など、渡し先がないときの扱いも決めます。',
    [
      choice(
        'giftRecipient',
        '渡す相手',
        ['次の席', '前の席', '今の場の札を出した人', '1人飛ばして次の席'],
        1,
      ),
      choice('giftFallback', '指定した相手がいないとき', ['渡せない', '次の席に渡す']),
      count('giftMin', '必要な手札の枚数', 2, 2, 128),
      choice('giftDraw', 'ドローの条件', ['指定しない', 'ドロー前だけ', 'ドロー後だけ']),
    ],
    `if (get(0, 0) < param(2)) return 0
  if (param(3) == 1 && get(17,0) || param(3) == 2 && !get(17,0)) return 0
  const target = arg(param(0))
  return target == 0 && param(1) ? arg(0) : target`,
  ),
  discard: recipe(
    '札を捨てられる条件を決める',
    '手札の枚数と場の状態、ドロー済みかどうかで決めます。渡す操作と合わせて手番に1回です。',
    [
      count('dropMin', '必要な手札の枚数', 5, 2, 128),
      choice('dropField', '場の条件', ['指定しない', '場が空のときだけ', '場に札があるときだけ']),
      choice('dropDraw', 'ドローの条件', ['指定しない', 'ドロー前だけ', 'ドロー後だけ']),
    ],
    `if (arg(0) < param(0)) return 0
  if (param(1) == 1 && arg(2) > 0 || param(1) == 2 && arg(2) == 0) return 0
  if (param(2) == 1 && arg(1) || param(2) == 2 && !arg(1)) return 0
  return 1`,
  ),
  firstWin: recipe(
    '終局のタイミングを決める',
    '個人戦で、上がった人数や残っている人数に応じて終局します。残り1人になると、ここでの設定に関係なく終局します。',
    [
      choice('finishBy', '終局する条件', [
        '指定した人数が上がったとき',
        '残りが指定人数以下のとき',
        '1人以上上がってから指定手数に達したとき',
      ]),
      count('finishCount', '終局の基準にする人数', 2, 1, 64),
      count('finishMoves', '手数の指定を使う場合の手数', 30, 1, 4096),
    ],
    `if (param(0) == 2) return arg(1) > 0 && arg(4) >= param(2) ? 1 : 0
  if (arg(0) == 0) return 0
  return param(0) == 1 ? (arg(2) <= param(1) ? 1 : 0) : (arg(1) >= param(1) ? 1 : 0)`,
  ),
  penalty: recipe(
    '誤宣言の枚数に応じて引く',
    '式を含めて使った札を数えます。計算した枚数に上限を設け、実際に引ける枚数まで補充します。',
    [
      choice(
        'foulBasis',
        '計算方法',
        ['使った枚数', '使った枚数の半分（切り上げ）', '使った枚数の2倍', '固定枚数'],
        1,
      ),
      count('foulExtra', '加える枚数、または固定枚数', 0, 0, 128),
      count('foulCap', 'ペナルティの上限', 5, 0, 128),
    ],
    `let n = arg(0)
  if (param(0) == 1) n = (n + 1) / 2
  if (param(0) == 2) n *= 2
  if (param(0) == 3) n = 0
  return min(param(2), n + param(1))`,
    '46',
  ),
}

export function matchingPolicy(id: SystemRule | undefined, source: string, params: Param[]) {
  const part = id && policies[id]
  if (!part || source !== part.source || part.params.length !== params.length) return
  if (
    !part.params.every(
      (p, i) =>
        p.kind === params[i].kind &&
        p.min === (params[i].min ?? undefined) &&
        p.max === (params[i].max ?? undefined) &&
        JSON.stringify(p.options ?? []) === JSON.stringify(params[i].options ?? []),
    )
  )
    return
  return part
}

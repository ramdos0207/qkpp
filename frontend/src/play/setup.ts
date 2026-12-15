import builtins from '../rules/builtins.json' with { type: 'json' }
import { allowedKinds, cardsOnly, penaltyText, replaced, ruleLabel } from './mode'
import {
  activeRules,
  cardList,
  classicRules,
  hasRule,
  isClassic,
  moduleKey,
  numberRules,
  parameterList,
  presetLabel,
  systemRules,
  type Module,
  type Param,
  type Settings,
} from '../rules/types'

// A player can name a module freely. Only describe the effects of a bundled
// rule when its validated Wasm hash AND parameter declarations match.
const known = new Map(
  (builtins as Module[]).map((mod) => [
    moduleKey(mod),
    { name: mod.name, labels: mod.params.map((param) => param.description) },
  ]),
)
export const builtinRule = (mod: Module) => known.get(moduleKey(mod))
export const builtinName = (mod: Module) => builtinRule(mod)?.name
const ranks = 'A23456789TJQKX'
const refill = { fifo: '古い順', shuffle: 'シャッフル', none: '補充なし' }

export function moduleName(mod: Module) {
  return mod.replaces ? mod.name + '（' + systemRules[mod.replaces].name + 'を差し替え）' : mod.name
}

/** A saved draft may retain both families. Only one representation can be
 * evaluated on this table, even while the other remains in the editor. */
export function dormantRules(settings: Settings) {
  const skipped = isClassic(settings) ? numberRules : classicRules
  return activeRules(settings).filter(
    (id) => skipped.includes(id) || (id === 'exchangeOrder' && !hasRule(settings, 'exchange')),
  )
}

export function includedRules(settings: Settings) {
  const skipped = dormantRules(settings)
  return activeRules(settings).filter(
    (id) => !skipped.includes(id) && !settings.modules.some((mod) => mod.replaces === id),
  )
}

export function ruleNames(settings: Settings) {
  return includedRules(settings)
    .map((id) => systemRules[id].name)
    .join('・')
}

// A module can draw from the common pile on an accepted move even if neither
// the normal draw action nor a penalty draw is enabled.
export function usesDeck(settings: Settings) {
  return (
    hasRule(settings, 'draw') ||
    hasRule(settings, 'penalty') ||
    settings.modules.some((mod) => {
      const name = builtinName(mod)
      return !name || name === '次の人が2枚引く'
    })
  )
}

export function closing(settings: Settings) {
  const rules = settings.modules.map(builtinName)
  if (rules.includes('2対2のチーム戦') || rules.includes('2対2で味方の手札だけ公開'))
    return '組の1人が上がったら勝ち'
  return ruleLabel(settings, 'firstWin', '最初の1人が上がる', '全員の順位が決まる')
}

export function exchangeLabel(settings: Settings) {
  if (!hasRule(settings, 'exchange')) return 'なし'
  const method = replaced(settings, 'exchange') ? '枚数を差し替え' : '前局の順位に従って交換'
  const order = ruleLabel(settings, 'exchangeOrder', '数字順（Aが最弱）', '普通の大富豪の順')
  return method + '・' + (replaced(settings, 'exchangeOrder') ? '強さを差し替え' : order)
}

export function extraActions(settings: Settings) {
  const legacy = settings.modules.some((mod) => builtinName(mod) === '1枚渡す・捨てる')
  const operations = []
  if (hasRule(settings, 'give') || (legacy && ruleValue(settings, 'give')))
    operations.push(replaced(settings, 'give') ? '渡す（差し替え）' : '1枚渡す')
  if (hasRule(settings, 'discard') || (legacy && ruleValue(settings, 'discard')))
    operations.push(replaced(settings, 'discard') ? '捨てる（差し替え）' : '1枚捨てる')
  if (!operations.length) return ''
  return operations.join('か') + '。1手番に1回まで'
}

export function ruleValue(cfg: Settings, key: string) {
  if (Object.hasOwn(cfg.params, key)) return cfg.params[key]
  return parameterList(cfg).find((p) => p.key === key)?.default ?? 0
}

export function parameter(cfg: Settings, param: Param) {
  if (param.kind === 'list') {
    if (param.key === 'deck') return cfg.deck
    if (Object.hasOwn(cfg.lists ?? {}, param.key)) return cfg.lists[param.key]
    return parameterList(cfg).find((p) => p.key === param.key)?.list
  }
  const number = ruleValue(cfg, param.key)
  if (param.kind === 'boolean') return number ? 'あり' : 'なし'
  if (param.kind === 'integer') return String(number)
  if (param.kind === 'choice') return param.options?.[number]
  const options = param.kind === 'cards' ? Array.from(ranks) : param.options || []
  return options.filter((_, i) => number & (1 << i)).join('・') || 'なし'
}

export function ruleDescription(mod: Module) {
  switch (builtinName(mod)) {
    case '出す枚数の上限':
      return '場に残す数の枚数だけを数えます。式の札は含みません。'
    case '双子素数縛り':
      return '差が2の素数がもう1つある素数を作ります。'
    case '小さい数で返す':
      return '同じ枚数で、場より小さい素数を出します。'
    case '2対2のチーム戦':
    case '2対2で味方の手札だけ公開':
      return '1・3席と2・4席が組み、どちらか1人が上がるとその組の勝ちです。'
    case '回文縛り':
      return '10進数で、前から読んでも後ろから読んでも同じ数に限ります。'
    case '1枚渡す・捨てる':
      return '手札が2枚以上なら、手番ごとに1回だけ表向きで行えます。'
    case '前局の勝者にハンデ':
      return '同じ参加者で再戦すると、前局の1位に適用します。'
    case '同じ数字かスートで返す':
      return '場にある札と数字かスートが同じ札を1枚出します。Xはどの札にも出せます。'
    case '誤宣言で半分引く':
      return '引く枚数を半分にし、端数を切り上げます。'
    case '札を選んで特殊効果':
      return '札の種類と出した位置によって、場流しや逆回りなどの効果が付きます。'
    case '倍数で特殊役':
      return '指定した数の倍数は素因数分解なしでも出せます。式を使う場合の正しさや、場の枚数・大小の条件は優先します。'
    case 'スートをそろえて返す':
      return '場の札に合わせて、出せるスートや色を絞ります。'
    case '素数の桁数制限':
      return '場に出す数をこの卓の進数で表したときの桁数を制限します。Xの1枚出しは対象外です。'
    case '同じマークで縛り':
      return '同じ場で先頭のスートや色が続くと、その次に出す札の先頭もそろえます。'
    case '一手だけ札を禁止':
      return '指定の札が出たら、その次の手で使える札が制限されます。パスやドローを挟んでも続きます。'
    case '前の場の札を封じる':
      return '新しい場の最初の手では、前の場で最後に出た札と同じ数字を使えません。'
    case '次の人が2枚引く':
      return '指定の札が出ると、対象の人が山札から追加で引きます。パス中の人も対象です。同時に逆回りになるときは新しい向きで数え、山札が足りないときは残りの枚数だけ引きます。'
    default:
      return ''
  }
}

export function openHandsNotice(settings: Settings) {
  const rules = settings.modules.map(builtinName)
  if (rules.includes(undefined))
    return '基本設定では全員の手札を公開します。追加ルールで公開対象を限定する場合があります。'
  if (rules.includes('2対2で味方の手札だけ公開'))
    return '手札は味方だけに公開されます。相手と観戦者には見えません。'
  if (rules.includes('観戦者には手札を伏せる'))
    return '手札を対局者に公開します。観戦者には見えません。'
  return '対局中は全員の手札が対局者と観戦者に公開されます。'
}

export function deck(cfg: Settings) {
  const cards = cardList(cfg.deck)
  const jokers = cards.filter((rank) => rank === 14).length || cfg.jokers
  const plain = cards.filter((rank) => rank !== 14).length
  return { plain, jokers, perDeck: plain + jokers }
}

/** Public counts only. A user module may change the deal at setup, so never
 * infer per-seat counts for an unknown module or run it in this page. */
export function seating(settings: Settings, players: number, previous: number[], capacity: number) {
  const rules = settings.modules.map(builtinName)
  const team = rules.includes('2対2のチーム戦') || rules.includes('2対2で味方の手札だけ公開')
  const seats = team ? 4 : Math.max(players, 2)
  const extra = new Map<number, number>()
  const noX = new Set<number>()
  const all = hasRule(settings, 'dealAll')
  const uncertain = rules.includes(undefined)
  const { plain, jokers, perDeck } = deck(settings)
  let warning = ''
  if (team && players !== 4) {
    warning =
      capacity > 0 && capacity < 4
        ? 'チーム戦は4人制です。定員を4人以上に変更してください。'
        : 'チーム戦は4人制です。人数を4人にそろえてください。'
  }
  for (const rule of rules) {
    if (rule === 'ハンデ戦') {
      const seat = ruleValue(settings, 'seat') - 1
      if (seat >= seats) warning ||= 'ハンデの対象席がありません。人数か席番号を確認してください。'
      if (ruleValue(settings, 'noJoker')) noX.add(seat)
      extra.set(seat, (extra.get(seat) ?? 0) + ruleValue(settings, 'extra'))
    } else if (rule === '前局の勝者にハンデ' && previous.length) {
      const seat = previous[0]
      extra.set(seat, (extra.get(seat) ?? 0) + ruleValue(settings, 'winnerExtra'))
    }
  }
  const added = [...extra.values()].reduce((sum, n) => sum + n, 0)
  const required = (all ? 1 : settings.handSize) * seats + added
  const minimum = Math.max(1, Math.ceil(required / perDeck))
  const copies = settings.decks || Math.max(Math.ceil(seats / 4), minimum)
  const total = copies * perDeck
  // A replacement may choose a different hand size.
  if (!replaced(settings, 'dealAll')) {
    if (all && (added || noX.size)) {
      warning ||= '全札配りでは追加配札やXなしのハンデを指定できません。'
    } else if (minimum > copies) {
      warning ||=
        seats +
        '人で配るには札が' +
        (required - total) +
        '枚足りません。デッキ数を自動か' +
        minimum +
        '組以上にしてください。'
    } else if ([...extra.values()].some((n) => n + settings.handSize > 128)) {
      warning ||= '追加後の手札が128枚を超えます。ハンデを減らしてください。'
    } else if (
      [...noX].reduce((sum, i) => sum + settings.handSize + (extra.get(i) ?? 0), 0) >
      plain * copies
    ) {
      warning ||= 'ハンデの席に配る通常の札が足りません。X以外の札を増やしてください。'
    }
  }
  return {
    seats,
    team,
    uncertain,
    extra,
    noX,
    warning,
    perDeck,
    jokers,
    copies,
    total,
    remaining: all ? 0 : total - required,
  }
}

export function ruleChanges(before: Settings, after: Settings) {
  const changed: string[] = []
  function compare(label: string, a: string, b: string) {
    if (a !== b) changed.push(label + '　' + a + ' → ' + b)
  }
  compare('ルール', presetLabel(before), presetLabel(after))
  const oldRules = includedRules(before)
  const current = includedRules(after)
  const removed = oldRules.filter((id) => !current.includes(id))
  const added = current.filter((id) => !oldRules.includes(id))
  if (removed.length)
    changed.push('外したルール　' + removed.map((id) => systemRules[id].name).join('・'))
  if (added.length)
    changed.push('加えたルール　' + added.map((id) => systemRules[id].name).join('・'))
  const describe = (cfg: Settings) => ({
    配札: ruleLabel(cfg, 'dealAll', '全札配り', cfg.handSize + '枚'),
    誤宣言: penaltyText(cfg),
    進数: cardsOnly(cfg) ? '使用しない' : cfg.base + '進数',
    出せる数: cardsOnly(cfg) ? '札で判定' : allowedKinds(cfg),
    山札の補充: ruleLabel(cfg, 'refill', refill[cfg.refill], '補充なし'),
    追加操作: extraActions(cfg) || 'なし',
    終局: closing(cfg),
  })
  const initial = describe(before)
  const next = describe(after)
  for (const key of Object.keys(next) as (keyof typeof next)[])
    compare(key, initial[key], next[key])
  compare('手札公開', before.openHands ? 'あり' : 'なし', after.openHands ? 'あり' : 'なし')
  compare(
    'デッキ数',
    before.decks ? before.decks + '組' : '自動',
    after.decks ? after.decks + '組' : '自動',
  )
  compare('Xの枚数', deck(before).jokers + '枚', deck(after).jokers + '枚')
  if (before.deck !== after.deck) {
    const old = cardList(before.deck)
    const next = cardList(after.deck)
    const updates = Array.from(ranks.slice(0, -1)).flatMap((rank, i) => {
      const a = old.filter((r) => r === i + 1).length
      const b = next.filter((r) => r === i + 1).length
      return a === b ? [] : [rank + ' ' + a + '→' + b]
    })
    if (updates.length) changed.push('1組の札　' + updates.join('、'))
  }
  return changed
}

// Compare a proposal with the last settings the player accepted, rather than
// a preset. An updated module may keep its name while changing its behaviour.
export function proposalChanges(before: Settings, after: Settings) {
  const changes = ruleChanges(before, after)
  const old = new Map(before.modules.map((m) => [moduleKey(m), m]))
  const current = new Map(after.modules.map((m) => [moduleKey(m), m]))
  const describe = (m: Module, others: Module[]) => {
    const duplicate = others.some((other) => other.name === m.name && other.hash !== m.hash)
    return moduleName(m) + (duplicate ? '（' + m.hash.slice(0, 8) + '）' : '')
  }
  for (const [key, mod] of old) {
    if (!current.has(key)) changes.push('外した自作ルール　' + describe(mod, after.modules))
  }
  for (const [key, mod] of current) {
    const previous = old.get(key)
    if (!previous) changes.push('加えた自作ルール　' + describe(mod, before.modules))
    else if (previous.name !== mod.name)
      changes.push('ルール名　' + previous.name + ' → ' + mod.name)
  }
  const shared = [...old.keys()].filter((k) => current.has(k))
  const order = [...current.keys()].filter((k) => old.has(k))
  if (order.some((key, i) => key !== shared[i]))
    changes.push('適用順　' + order.map((key) => current.get(key)!.name).join(' → '))
  const prior = new Map(parameterList(before).map((p) => [p.key, p]))
  for (const param of parameterList(after)) {
    const oldParam = prior.get(param.key)
    if (!oldParam || (param.key === 'deck' && param.kind === 'list')) continue
    const a = parameter(before, oldParam) ?? ''
    const b = parameter(after, param) ?? ''
    if (a === b) continue
    const concise = (text: string) => (text.length > 60 ? text.slice(0, 56) + '…' : text)
    changes.push(param.description + '　' + concise(a) + ' → ' + concise(b))
  }
  return changes
}

// These are internal, stable destinations. Never turn a stored preference
// into a free-form URL or include invitation keys in synced settings.
export type Destination = { path: string; name: string; group: string; keywords: string }
export const legacyPrimeCharts = new Map([
  ['stats/pairs', 2],
  ['stats/triples', 3],
  ['stats/quads', 4],
])

const sections: Record<string, string[][]> = {
  プレイ: [
    ['guide', '使い方', 'ヘルプ ガイド 遊び方 友達 招待 初心者'],
    ['guide/rules', 'ルールの組み合わせ方', 'ヘルプ 使い方 名前付き 作成 お手本'],
    [
      'guide/assemblyscript',
      'AssemblyScript の書き方',
      'ルール 組み込み オブジェクト 関数 イベント コード API',
    ],
    ['guide/review', '局後検討の使い方', '復習 ヘルプ 手順'],
    [
      'guide/book',
      '図鑑に記録される条件',
      '使い方 初めて出した素数 実戦で出した素数 新種発見 ヘルプ',
    ],
    ['play', '対局ロビー', '部屋 待合室 入室 観戦 通信対局 連戦 bot'],
    ['play/templates', '部屋テンプレート', '保存 設定 bot ロビー'],
    ['history', '対局履歴', '局後検討 リプレイ 数譜 戦術 過去 検索'],
    ['history/all', 'すべての対局', '対局履歴 公開対局 局後検討 観戦'],
    ['events', '大会', 'リーグ スイス トーナメント 賞状 団体戦'],
  ],
  ルール: [
    ['bots', 'bot編集', 'ボット 公式 お手本 コード 対局 作成 公開 AssemblyScript'],
    [
      'guide/bot-sdk',
      'bot SDK',
      'ボット 使い方 関数 候補 ブック 仕様 API ドキュメント AssemblyScript',
    ],
    ['rules', 'ルールとプリセット', '自作 プリセット 合成数 半素数 編集 共有 Wasm 判定'],
    ['rules/compose/minimal', '空のゲーム', 'ルール 作成 条件 追加 自由'],
    [
      'rules/compose/standard',
      '素数大富豪を編集',
      '組み合わせ 公式 標準 57 グロタンカット 1729 ラマヌジャン革命 X ジョーカー',
    ],
    ['rules/compose/beginner', '初心者向けの素数大富豪を編集', '組み合わせ 公式 入門 偶数'],
    ['rules/compose/semiprime', '半素数大富豪を編集', '組み合わせ 公式 素因数'],
    ['rules/compose/composite', '合成数大富豪を編集', '組み合わせ 公式 素因数分解 式'],
    ['rules/compose/classic', '普通の大富豪を編集', '階段 革命 交換 8切り スペ3返し'],
  ],
  素数判定: [
    ['math', '素数判定', '素因数分解 調べる 計算 合成数 判定ツール 並べ替え 最大素数 大会 対面'],
    ['math/hand', '手札から探す', '候補 絞り込み 革命 残る札 組み切り'],
    ['math/check', '合成数出しの検算', '素因数分解 式 積 累乗'],
    ['math/live', '対局支援', '対面 審判 審判+記録 時計 オフライン 数譜'],
  ],
  統計: [
    ['stats/book', '素数図鑑', '初めて出した素数 実戦で出した素数 出会い 新種発見 すれ違い'],
    [
      'stats/primes',
      '素数の早見表',
      '2枚以下の素数 3枚以下の素数 4枚以下の素数 2枚素数表 3枚素数表 4枚素数表 1枚出し 2枚出し 3枚出し 4枚出し 図鑑 達成率',
    ],
    ['stats/sky', '夜空ビュー', 'ウラム 螺旋 星 図鑑'],
    ['stats/numbers', '成績・戦術', '戦術エクスプローラー 勝率 枚数 誤宣言 初手 先手 後手 返し'],
    ['stats/leaders', 'ランキング', 'レート 順位 スコア'],
    ['stats/awards', '実績', 'バッジ 獲得'],
    ['stats/certificate', '段級位', '免状 PDF'],
  ],
  学習: [
    ['learn', '今日の学習', '問題 デイリー'],
    [
      'learn/tutorial',
      '遊び方',
      'はじめる 入門 チュートリアル 基本 ルール 57 革命 1729 X ジョーカー 1001 判定のコツ',
    ],
    ['learn/puzzles', '詰め素数大富豪', '詰め問題 解く 作品集 レート'],
    ['learn/editor', '局面エディタ', '詰め 作る 作品 公開 指し直し 検討'],
    ['learn/solo', '一人で遊ぶ', 'ひとりで遊ぶ bot ボット 対局'],
    ['learn/time', 'タイムアタック', '時間 早出し 全出し'],
    ['learn/daily', 'デイリーチャレンジ', '今日の手札 タイム'],
  ],
  '設定・ユーザー': [
    ['notices', '通知', 'お知らせ 未読 招待'],
    ['user', 'ユーザー', 'アカウント フレンド プロフィール アイコン フォロー'],
    ['clubs', 'クラブ', '団体 フレンド 同好会'],
    ['feedback', 'フィードバック', '意見 要望 改善 不具合 報告 感想'],
    ['licenses', 'OSS ライセンス', 'オープンソース 著作権 フォント'],
    ['settings/home', 'ホームの設定', 'よく使う機能 ショートカット bot 人数'],
    ['settings/controls', '操作の設定', 'キーボード 手札 パス 確認'],
    ['settings/display', '表示の設定', '並べ替え テーマ ダーク 卓 サイズ 配色 数字 表記'],
    ['settings/sound', '音の設定', '効果音 BGM 音量'],
    ['settings/notices', '通知の設定', 'おやすみ 手番 ブラウザ'],
    ['settings/a11y', 'アクセシビリティ', '文字 拡大 動き アニメーション'],
    ['settings/backup', '設定を書き出す', '読み込み 保存 バックアップ'],
  ],
}
export const destinations: Destination[] = Object.entries(sections).flatMap(([group, data]) =>
  data.map(([path, name, keywords]) => ({ group, path, name, keywords })),
)
export const linkDefaults = 'events,history,rules'
const byPath = new Map(destinations.map((d) => [d.path, d]))
export type PageLink = Pick<Destination, 'path' | 'name'>

// Old notifications and book entries can point to retired lessons.
export function isUnknownLesson(route: string[] | string = '') {
  const [section, lesson] =
    typeof route === 'string' ? route.replace(/^\/?#?\/?/, '').split('/', 2) : route
  return section === 'learn' && !!lesson && !byPath.has('learn/' + lesson)
}

function links(...paths: string[]): Destination[] {
  return paths.flatMap((path) => byPath.get(path) ?? [])
}

export const playCards = links('events', 'history', 'rules', 'bots')
export const learnCards = [
  { path: 'learn/tutorial', name: '遊び方' },
  { path: 'learn/puzzles', name: '詰め問題' },
  { path: 'learn/editor', name: '局面エディタ' },
  { path: 'learn/solo', name: '一人で遊ぶ' },
]
export const statsTabs = [
  ['book', '図鑑'],
  ['sky', '夜空'],
  ['numbers', '成績・戦術'],
  ['leaders', 'ランキング'],
  ['awards', '実績'],
  ['certificate', '段級位'],
]
export const mathTabs = [
  { path: 'math', name: '素数判定' },
  { path: 'math/hand', name: '手札から探す' },
  { path: 'math/live', name: '対局支援' },
]
export const navigation = [
  { path: '', name: 'ホーム', pages: [] },
  { path: 'play', name: 'プレイ', pages: playCards },
  { path: 'math', name: '素数判定', pages: mathTabs },
  {
    path: 'stats',
    name: '統計',
    pages: statsTabs.map(([slug, name]) => ({ path: 'stats/' + slug, name })),
  },
  { path: 'learn', name: '学習', pages: learnCards },
]
export const footerPages = links('guide', 'licenses')
export const settingsPages = destinations.filter((item) => item.path.startsWith('settings/'))

export function userTabs(admin: boolean): PageLink[] {
  const tabs = [
    { path: 'user', name: 'プロフィール' },
    { path: 'user/edit', name: '編集' },
    { path: 'user/search', name: 'つながり' },
    { path: 'user/privacy', name: '公開範囲' },
    { path: 'user/settings', name: 'アカウント' },
    ...links('clubs'),
  ]
  if (admin) {
    tabs.push({ path: 'feedback/admin', name: 'フィードバック一覧' })
    tabs.push({ path: 'user/admin', name: '初期データ' })
  }
  return tabs
}

export function storedLinks(value: string) {
  const list = typeof value === 'string' ? value : linkDefaults
  const paths = list.split(',').map((path) => (legacyPrimeCharts.has(path) ? 'stats/primes' : path))
  return [...new Set(paths)].filter((path) => byPath.has(path)).slice(0, 6)
}
export function selectedLinks(value: string) {
  return links(...storedLinks(value))
}
export function searchLinks(input: string) {
  const normalize = (s: string) =>
    s
      .normalize('NFKC')
      .toLowerCase()
      .replace(/[ぁ-ゖ]/g, (c) => String.fromCharCode(c.charCodeAt(0) + 96))
  const keywords = normalize(input).split(/\s+/).filter(Boolean)
  if (!keywords.length) return destinations
  const matches = destinations.flatMap((item) => {
    const name = normalize(item.name)
    const group = normalize(item.group)
    const text = normalize(item.keywords)
    let score = 0
    for (const k of keywords) {
      if (name === k) score += 16
      else if (name.startsWith(k)) score += 8
      else if (name.includes(k)) score += 4
      else if (group.includes(k)) score += 2
      else if (text.includes(k)) score++
      else if (!item.path.includes(k)) return []
    }
    return [{ item, score }]
  })
  return matches.sort((a, b) => b.score - a.score).map((m) => m.item)
}

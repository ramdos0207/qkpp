import { ranks } from './notation'
import { practiceToken, readPractice } from './practice'
export function drillSets(uid: string) {
  const pool = Array.from(ranks.slice(0, -1))
  const two = pool.flatMap((first) => Array.from('A379JK', (last) => first + last))
  return [
    {
      name: '2枚出し',
      list: two,
      about: '末尾に置ける札を中心に、Q7とQKのような絵札の組み合わせを覚えます。',
    },
    {
      name: '3枚で偶数を使う',
      list: [
        '88A',
        '883',
        '887',
        '889',
        'QT7',
        'QT9',
        'QTA',
        '8Q3',
        'TQJ',
        'QTK',
        'QQ3',
        '46J',
        '42K',
        '86K',
        '44A',
        '447',
        '449',
        '4T3',
        '6T7',
        '683',
        '66A',
        '667',
        '86J',
        'T87',
        'T83',
        '8T9',
        'TT9',
        '4QJ',
      ],
      about: '手元に残りがちな偶数札を2枚ずつ消費する組み合わせです。',
    },
    {
      name: '絵札の切り札',
      list: [
        'KTJ',
        'KJJ',
        'KQJ',
        'KJK',
        'KKJ',
        'JQK',
        'TJK',
        'JTK',
        'QQK',
        'QQJ',
        'QJJ',
        'QKT',
        'KTQJ',
        'KJQJ',
        'KTJK',
        'KQJK',
        'KQQJ',
        'KKQJ',
        'KKKJ',
        'QKQK',
        'JQJK',
        'KJTK',
        'TKQJ',
        'JJQK',
      ],
      about: '3枚以上の強い絵札の組み合わせと、素数に見える合成数を見分けます。',
    },
    {
      name: '1001チェック',
      list: [
        '6727',
        'A33A',
        'A729',
        '237A',
        '9947',
        '2T3',
        '7A83',
        '987A',
        '88663',
        'JK3',
        '3599',
        '6993',
        'AAK',
        '37K',
        'J37',
        'K997',
        'KQ3',
        'KK7',
        '3A57',
        '5A99',
        '7567',
        '37T9',
        '357A',
        '6297',
      ],
      about: '下3桁と残りの桁の差を使って、7・11・13の倍数を見抜きます。',
    },
    {
      name: '自分の暗記リスト',
      list: readPractice(uid),
      about: 'この端末で登録した数を練習します。判定結果や詰めの復習からも追加できます。',
    },
  ]
}
export type Review = { right: number; wrong: number; streak: number; due: number }

export function weakCards(sets: ReturnType<typeof drillSets>, history: Record<string, Review>) {
  // One-off selections from the collection are gone when the drill is reopened.
  const prior = Object.keys(history).filter((t) => t && practiceToken(t) === t)
  return Array.from(new Set([...sets.flatMap((s) => s.list), ...prior])).filter(
    (c) => history[c]?.wrong > 0 && history[c]?.streak < 3,
  )
}

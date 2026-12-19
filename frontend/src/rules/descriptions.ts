import type { Preset } from './types'

export const descriptions: Record<Preset | 'doubt' | 'minimal', string> = {
  standard: '場と同じ枚数で、より大きな素数を出します。57で場が流れ、1729で革命が起きます。',
  beginner: '偶数の札を半分に減らし、誤宣言で引く札を1枚にしています。',
  composite:
    '合成数と素因数分解の式を一緒に出します。式なしで出せるのは、Xの1枚出しと57（グロタンカット）、1729（ラマヌジャン革命）だけです。',
  semiprime: '素数の代わりに、2つの素数の積である半素数を出します。',
  classic: '同じ数字の組や階段で出します。8切りや革命があります。',
  doubt: '札を1枚ずつ伏せて出し、ほかの人が順番に宣言を疑えます。',
  minimal: '配札と上がりの判定だけを用意しています。選んだ札をそのまま出せます。',
}

export interface Play {
  number: string
  text: string
  prime: boolean
  probable?: boolean
  special: boolean
  values: number[]
}
export interface SetOfPlays {
  moves: Play[]
  partial: boolean
  joker: boolean
}

export const face = (play: Play) => play.text.split('=')[0]
export const ranksUsed = (play: Play) => play.text.replace(/[=*^]/g, '')
export const isCut = (play: Play) => play.text === 'X' || (play.special && play.number === '57')
export const strength = (play: Play, reverse = false) => {
  if (isCut(play)) return 3
  if (play.special) return 1
  const threshold = reverse ? [0, 2, 13, 113, 1123] : [0, 13, 1213, 131011, 13101211]
  const limit = threshold[face(play).length]
  return limit && (reverse ? Number(play.number) <= limit : Number(play.number) >= limit) ? 2 : 0
}

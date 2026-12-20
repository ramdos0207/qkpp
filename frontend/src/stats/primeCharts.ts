import { primePages } from '../destinations'
import { digits, ranks } from '../numbers/notation'
import type { Book } from './model'

export const cardRanks = Array.from(ranks.slice(0, 13))
export const endings = Array.from('A379JK')
const maxCards = Math.max(...primePages.map(({ cards }) => cards))

// Even KKKK is only 13131313. Test the possible hands, not every integer up to it.
function isPrime(n: number) {
  if (n < 2) return false
  for (let d = 2; d * d <= n; d++) if (n % d === 0) return false
  return true
}

function buildCharts() {
  const recipes = new Map<string, string>()
  function visit(prefix: string) {
    for (const last of prefix ? endings : cardRanks) {
      const recipe = prefix + last
      const number = digits(recipe)
      if (isPrime(Number(number))) recipes.set(recipe, number)
    }
    if (prefix.length + 1 < maxCards) {
      for (const rank of cardRanks) visit(prefix + rank)
    }
  }
  visit('')
  return primePages.map(({ slug, cards }) => {
    const numbers = new Set<string>()
    for (const [recipe, number] of recipes) {
      if (recipe.length <= cards) numbers.add(number)
    }
    return { slug, cards, recipes, numbers: [...numbers].sort((a, b) => Number(a) - Number(b)) }
  })
}

let charts: ReturnType<typeof buildCharts> | undefined

export function primeCollections(book: Book) {
  charts ??= buildCharts()
  const played = new Map<string, string[]>()
  for (const entry of book.entries) {
    // A guest's temporary plays also have recipes, but do not count toward completion.
    if (entry.hnp && entry.number.length <= 2 * maxCards) played.set(entry.number, entry.recipes)
  }
  return charts.map(({ slug, cards, recipes, numbers }) => {
    // The server already reports the two-card collection. Longer plays must fit this page's limit.
    const missing =
      cards === 2
        ? book.missing
        : numbers.filter(
            (n) =>
              !played.get(n)?.some((recipe) => recipe.length <= cards && recipes.get(recipe) === n),
          )
    const total = cards === 2 ? book.total : numbers.length
    const collected = total - missing.length
    // Keep the existing whole percentages for pairs and show even one new prime for larger sets.
    const scale = 10 ** (cards - 2)
    const percent = Math.floor((collected * 100 * scale) / total) / scale
    return { slug, cards, recipes, played, missing, total, collected, percent }
  })
}

export type PrimeCollection = ReturnType<typeof primeCollections>[number]

// One-digit cards leave only the last digit to look up. Otherwise the same
// two-digit ranks belong together regardless of their positions in the hand.
export function primeRows(recipes: Map<string, string>, cards: number, places: number) {
  const groups = new Map<string, { recipe: string; number: string; singles: string }[]>()
  for (const [recipe, number] of recipes) {
    if (recipe.length !== cards || number.length !== places) continue
    const key =
      places === cards
        ? number.slice(0, -1)
        : Array.from(recipe)
            .filter((r) => 'TJQK'.includes(r))
            .sort((a, b) => ranks.indexOf(a) - ranks.indexOf(b))
            .join('')
    const items = groups.get(key) ?? []
    items.push({ recipe, number, singles: recipe.replace(/[TJQK]/g, '').replaceAll('A', '1') })
    groups.set(key, items)
  }
  return Array.from(groups, ([key, items]) => ({
    key,
    items: items.sort(
      (a, b) => Number(a.singles) - Number(b.singles) || Number(b.number) - Number(a.number),
    ),
  })).sort((a, b) => Number(digits(a.key)) - Number(digits(b.key)))
}

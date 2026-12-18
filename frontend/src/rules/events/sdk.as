// AssemblyScript bindings. A new instance runs for each callback.
// Card identities, movement, permissions and all durable state live in Rust.
@external("events", "call")
declare function call(key: string, a: i32, b: i32, c: i32): i32
function op(key: string, a: i32 = 0, b: i32 = 0, c: i32 = 0): i32 {
  return call(key, a, b, c)
}
function ptr(s: string): i32 {
  return changetype<i32>(s)
}
function text(key: string, a: i32 = 0, b: i32 = 0, c: i32 = 0): string {
  const n = op(key, a, b, c)
  if (n == 0) return ""
  const bytes = new ArrayBuffer(n)
  op("copy", changetype<i32>(bytes))
  return String.UTF16.decode(bytes)
}
export function emit(s: string): void {
  op("emit", ptr(s))
}
export class State {
  constructor(
    private zone: string,
    private seat: i32 = 0,
  ) {}
  @operator("[]") get(k: string): string {
    return text("state", ptr(this.zone), this.seat, ptr(k))
  }
  @operator("[]=") set(k: string, v: string): void {
    op("set", ptr(this.zone), this.seat, ptr(k))
    op("write", ptr(v))
  }
}
export const gameState = new State("game")
export const turnState = new State("turn")
export const fieldState = new State("field")
export class Local {
  constructor(private scope: string) {}
  get gameState(): State {
    return new State("game/" + this.scope)
  }
  get turnState(): State {
    return new State("turn/" + this.scope)
  }
  get fieldState(): State {
    return new State("field/" + this.scope)
  }
  get playerState(): State {
    return new State("player/" + this.scope, currentPlayer.seat)
  }
}
class Params {
  int(key: string): i32 {
    return op("param", ptr(key))
  }
  string(key: string): string {
    return text("paramString", ptr(key))
  }
  bool(key: string): bool {
    return this.int(key) != 0
  }
}
export const params = new Params()
export class Destination {
  constructor(public id: i32) {}
}
export class Card {
  private generation: i32
  constructor(
    private id: i32,
    private record: i32 = -1,
  ) {
    this.generation = op("generation", id)
  }
  // Identity within this deal, including duplicate cards and jokers.
  sameAs(other: Card): bool {
    return this.id == other.id && (max(0, this.record) >> 12) == (max(0, other.record) >> 12)
  }
  get rank(): i32 {
    return op("rank", this.id, this.record)
  }
  get suit(): i32 {
    return op("suit", this.id, this.record)
  }
  get declared(): bool {
    return op("decl", this.id, this.record) >= 0
  }
  get declaration(): i32 {
    return op("decl", this.id, this.record)
  }
  get visible(): bool {
    return op("visible", this.id) != 0
  }
  get symbol(): string {
    return text("symbol", this.id, this.record)
  }
  show(): void {
    op("show", this.id, 1)
  }
  hide(): void {
    op("show", this.id, 0)
  }
  move(dest: Destination): void {
    if (this.record >= 0) assert(false)
    op("move", this.id, dest.id, this.generation)
  }
}
class Zone extends Destination {
  get length(): i32 {
    return op("length", this.id)
  }
  @operator("[]") get(i: i32): Card {
    return new Card(op("card", this.id, i))
  }
}
class Deck extends Zone {
  shuffle(): void {
    op("shuffle")
  }
}
export class Player extends Destination {
  get seat(): i32 {
    return this.id
  }
  get name(): string {
    return text("name", this.id)
  }
  get hand(): Zone {
    return new Zone(this.id)
  }
  get active(): bool {
    return op("active", this.id) != 0
  }
  get disqualified(): bool {
    return op("disqualified", this.id) != 0
  }
  get place(): i32 {
    return op("placeOf", this.id)
  }
  get state(): State {
    return new State("player", this.id)
  }
}
function seats(): Player[] {
  const a = new Array<Player>()
  for (let i = 0, n = op("seats"); i < n; i++) a.push(new Player(i))
  return a
}
export const players = seats()
export const currentPlayer = players[op("turn")]
export const playerState = currentPlayer.state
class Viewer {
  get spectator(): bool {
    return op("viewer") < 0
  }
  get player(): Player | null {
    return this.spectator ? null : players[op("viewer")]
  }
}
export const viewer = new Viewer()
export class Play extends Zone {
  get state(): State {
    return new State("play", this.id)
  }
  get player(): Player | null {
    const i = op("owner", this.id)
    return i < 0 ? null : players[i]
  }
  get tag(): string {
    const i = op("record", this.id)
    return i == -2 ? "" : text("tag", i)
  }
  get action(): Action | null {
    const i = op("record", this.id)
    return i == -2 ? null : new Action(i)
  }
}
class Field extends Destination {
  get length(): i32 {
    return op("length", -3)
  }
  @operator("[]") get(i: i32): Play {
    if (i < 0 || i >= this.length) assert(false)
    return new Play(-4 - i)
  }
}
export const deck = new Deck(-1)
export const discard = new Zone(-2)
export const field = new Field(-3)
export class Action {
  constructor(
    private record: i32 = -1,
    private prefix: string = "",
  ) {}
  get id(): string {
    return text("action", this.record)
  }
  get cards(): Card[] {
    return this.group("cards")
  }
  get allCards(): Card[] {
    return this.group("")
  }
  get tag(): string {
    return text("tag", this.record)
  }
  group(k: string): Card[] {
    const key = this.prefix + k
    const a = new Array<Card>()
    for (let i = 0, n = op("group", this.record, ptr(key), -1); i < n; i++)
      a.push(new Card(op("group", this.record, ptr(key), i), this.record))
    return a
  }
  groups(k: string): Action[] {
    const a = new Array<Action>(),
      name = this.prefix + k
    for (let i = 0, n = op("rows", this.record, ptr(name)); i < n; i++)
      a.push(new Action(this.record, name + "." + i.toString() + "."))
    return a
  }
  int(k: string): i32 {
    return op("input", this.record, ptr(this.prefix + k))
  }
  has(k: string): bool {
    return op("has", this.record, ptr(this.prefix + k)) != 0
  }
}
export const action = new Action()
export const form = action
class Move {
  constructor(
    private r: i32,
    private i: i32,
  ) {}
  get card(): Card {
    return new Card(op("moved", this.r, this.i), this.r)
  }
  get from(): Destination {
    return destination(op("from", this.r, this.i))
  }
  get to(): Destination {
    return destination(op("to", this.r, this.i))
  }
}
function destination(id: i32): Destination {
  if (id >= 0) return players[id]
  if (id == -1) return deck
  if (id == -2) return discard
  return field
}
export class Record {
  constructor(private r: i32) {}
  get player(): Player {
    return players[op("actor", this.r)]
  }
  get action(): Action {
    return new Action(this.r)
  }
  get tag(): string {
    return this.action.tag
  }
  get turn(): i32 {
    return op("turnNumber", this.r)
  }
  get elapsed(): i32 {
    return op("elapsed", this.r)
  }
  get nextPlayer(): Player | null {
    const seat = op("nextPlayer", this.r)
    return seat < 0 ? null : players[seat]
  }
  get moves(): Move[] {
    const a = new Array<Move>()
    for (let i = 0, n = op("moves", this.r); i < n; i++) a.push(new Move(this.r, i))
    return a
  }
}
class History {
  constructor(private game: i32 = -1) {}
  get length(): i32 {
    return this.game < 0 ? op("history") : op("pastHistory", this.game)
  }
  @operator("[]") get(i: i32): Record {
    assert(i >= 0 && i < this.length)
    return new Record(((this.game + 1) << 12) + i)
  }
}
export const history = new History()
export function accept(tag: string = ""): void {
  op("accept", ptr(tag))
}
export function reject(reason: string = ""): void {
  op("reject", ptr(reason))
}
export function nextTurn(p: Player | null = null): void {
  op("next", p == null ? -1 : p.seat)
}
export function continueTurn(): void {
  op("next", -2)
}
export function place(p: Player): void {
  op("place", p.seat)
}
export function disqualify(p: Player): void {
  op("disqualify", p.seat)
}
export function finish(ranks: i32[]): void {
  if (ranks.length != players.length) assert(false)
  for (let i = 0; i < ranks.length; i++) op("finish", i, ranks[i])
}
export function random(n: i32): i32 {
  return op("random", n)
}
export class BigInt {
  constructor(private s: string) {}
  static fromInt(n: i32): BigInt {
    return BigInt.fromString(n.toString())
  }
  static fromString(s: string): BigInt {
    return new BigInt(text("integer", ptr(s)))
  }
  toString(): string {
    return this.s
  }
  @operator("+") static add(a: BigInt, b: BigInt): BigInt {
    return new BigInt(text("+", ptr(a.s), ptr(b.s)))
  }
  @operator("-") static sub(a: BigInt, b: BigInt): BigInt {
    return new BigInt(text("-", ptr(a.s), ptr(b.s)))
  }
  @operator("*") static mul(a: BigInt, b: BigInt): BigInt {
    return new BigInt(text("*", ptr(a.s), ptr(b.s)))
  }
  @operator("/") static div(a: BigInt, b: BigInt): BigInt {
    return new BigInt(text("/", ptr(a.s), ptr(b.s)))
  }
  @operator("%") static mod(a: BigInt, b: BigInt): BigInt {
    return new BigInt(text("%", ptr(a.s), ptr(b.s)))
  }
  @operator("==") static eq(a: BigInt, b: BigInt): bool {
    return a.s == b.s
  }
  @operator("!=") static ne(a: BigInt, b: BigInt): bool {
    return a.s != b.s
  }
  @operator("<") static lt(a: BigInt, b: BigInt): bool {
    return op("cmp", ptr(a.s), ptr(b.s)) < 0
  }
  @operator(">") static gt(a: BigInt, b: BigInt): bool {
    return b < a
  }
  @operator("<=") static le(a: BigInt, b: BigInt): bool {
    return !(b < a)
  }
  @operator(">=") static ge(a: BigInt, b: BigInt): bool {
    return !(a < b)
  }
  pow(n: i32): BigInt {
    return new BigInt(text("pow", ptr(this.s), n))
  }
}
export function isSemiprime(n: BigInt): bool {
  return op("semiprime", ptr(n.toString())) != 0
}
export function isPrime(n: BigInt): bool {
  return op("prime", ptr(n.toString())) != 0
}
export function gcd(a: BigInt, b: BigInt): BigInt {
  return BigInt.fromString(text("gcd", ptr(a.toString()), ptr(b.toString())))
}

class PreviousState {
  constructor(
    private game: i32,
    private seat: i32,
  ) {}
  @operator("[]") get(key: string): string {
    return text("pastState", this.game, this.seat, ptr(key))
  }
}
class PreviousPlayer {
  constructor(
    private game: i32,
    public seat: i32,
  ) {}
  get place(): i32 {
    return op("pastPlace", this.game, this.seat)
  }
  get state(): PreviousState {
    return new PreviousState(this.game, this.seat)
  }
}
class PreviousGame {
  constructor(private index: i32) {}
  get history(): History {
    return new History(this.index)
  }
  get gameState(): PreviousState {
    return new PreviousState(this.index, -1)
  }
  get players(): PreviousPlayer[] {
    const list = new Array<PreviousPlayer>()
    for (let i = 0; i < players.length; i++) list.push(new PreviousPlayer(this.index, i))
    return list
  }
}
class Games {
  get length(): i32 {
    return op("games")
  }
  @operator("[]") get(i: i32): PreviousGame {
    assert(i >= 0 && i < this.length)
    return new PreviousGame(i)
  }
}
export const games = new Games()
export function finishSeries(ranks: i32[] | null = null): void {
  if (ranks == null) {
    op("series", -1)
    return
  }
  assert(ranks.length == players.length)
  for (let i = 0; i < ranks.length; i++) op("series", i, ranks[i])
}

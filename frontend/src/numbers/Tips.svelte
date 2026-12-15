<script lang="ts">
  import { digits, normalize, factors, verdict } from './notation'
  import { compute, type NumberResult } from './compute'
  import { mark } from './api'

  let input = '6727'
  let error = ''
  let result: NumberResult | undefined
  let checking = false
  $: value = digits(normalize(input))
  $: valid = /^[1-9][0-9]{1,21}$/.test(value)
  $: blocks = valid ? (value.match(/.{1,3}(?=(?:.{3})*$)/g) ?? []) : []
  $: sum = valid ? Array.from(value, Number).reduce((a, b) => a + b, 0) : 0
  $: diff = blocks.reduce((a, b, i) => a + Number(b) * ((blocks.length - i) % 2 ? 1 : -1), 0)
  $: divisors = [7, 11, 13].filter((d) => diff % d === 0 && value !== String(d))
  async function check() {
    checking = true
    error = ''
    try {
      result = await compute<NumberResult>({ op: 'number', input: value })
      mark(result.number)
    } catch (e) {
      error = (e as Error).message
    } finally {
      checking = false
    }
  }
</script>

<div class="stack">
  <h2>1001チェックを試す</h2>
  <p>
    1001 = 7 × 11 × 13
    です。右から3桁ずつ区切って交互に足し引きすると、元の数との差は1001の倍数になります。
  </p>
  <div class="panel stack">
    <label class="field">
      2〜22桁の整数または札<input class="number" bind:value={input} maxlength="22" />
    </label>
    <div class="row">
      {#each ['6727', 'QK', 'KTJ', '1729', '88663'] as sample}
        <button on:click={() => (input = sample)}>{sample}</button>
      {/each}
    </div>
    {#if valid}
      <p class="number">{value}</p>
      <div>
        <h3>1. 一の位</h3>
        {#if /[024568]$/.test(value)}2または5で割れるので合成数です。
        {:else}2でも5でも割り切れません。{/if}
      </div>
      <div>
        <h3>2. 各桁の和</h3>
        <p class="number">{Array.from(value).join(' + ')} = {sum}</p>
        <p>{sum % 3 === 0 ? '3で割り切れるので合成数です。' : '3では割り切れません。'}</p>
      </div>
      <div>
        <h3>3. 3桁ずつの差</h3>
        <p class="number">
          {[...blocks]
            .reverse()
            .map((v, i) => (i === 0 ? '' : i % 2 ? ' − ' : ' + ') + v)
            .join('')} = {diff}
        </p>
        {#if divisors.length}<p>{divisors.join('・')}で割り切れるので合成数です。</p>
        {:else}<p>
            7・11・13は元の数の真の約数ではありません。ほかの素因数が残っている場合もあります。
          </p>{/if}
      </div>
      <div><button class="primary" disabled={checking} on:click={check}>答えを確認</button></div>
      {#if result && result.number === value}
        <strong class:accent={result.prime}>{verdict(value, result.prime)}</strong>
        {#if !result.prime && result.factors}<span class="number">
            {factors(result.factors)}
          </span>{/if}
      {/if}
      {#if error}<p class="error">{error}</p>{/if}
    {:else}<p class="error">2〜22桁の整数を指定してください。Xと先頭の0は使えません。</p>{/if}
  </div>
  <h2>何を残すか</h2>
  <p>
    2枚以上の素数では、最後に置ける札を先に数えると手が組みやすくなります。A・3・7・9・J・K・Xが候補です。QはQ7やQKで使うほか、QT7のように偶数札をまとめて使う方法もあります。
  </p>
  <p>
    絵札が強い局面では、最初に切り札を決めてから残りの札で素数を作ってみましょう。逆に手札を増やして一気に上がる戦術もあります。
  </p>
  <div class="row">
    <a href="#/learn/puzzles/detour">誤宣言を使う詰め</a>
    <a href="#/learn/drill">素数の暗記練習</a>
  </div>
</div>

<style>
  h3 {
    margin-bottom: 4px;
  }
  p.number {
    font-size: var(--lg);
    font-weight: 700;
  }
</style>

<script lang="ts">
  import { digits, factors, verdict, thousandAndOne, twoThousandAndOne } from './notation'
  import { compute, type NumberResult } from './compute'
  import { mark } from './api'

  let input = $state('6727')
  let error = $state('')
  let result = $state<NumberResult>()
  let checking = $state(false)
  const value = $derived(digits(input))
  const valid = $derived(/^[1-9][0-9]{1,21}$/.test(value))
  const multipleOf2Or5 = $derived(/[024568]$/.test(value))
  const check1001 = $derived(thousandAndOne(valid ? value : ''))
  const check2001 = $derived(twoThousandAndOne(valid ? value : '0'))
  const sum = $derived(valid ? Array.from(value, Number).reduce((a, b) => a + b, 0) : 0)
  const divisors1001 = $derived(
    [7, 11, 13].filter((d) => check1001.diff % d === 0 && value !== String(d)),
  )
  const divisors2001 = $derived(
    [23, 29].filter((d) => check2001.diff % BigInt(d) === 0n && value !== String(d)),
  )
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
  <h2>1001チェックと2001チェック</h2>
  <div class="panel stack">
    <label class="field">
      2〜22桁の整数または札<input class="number" bind:value={input} maxlength="22" />
    </label>
    <div class="row">
      {#each ['6727', '4117', 'QK', 'KTJ', '1729', '88663'] as sample}
        <button onclick={() => (input = sample)}>{sample}</button>
      {/each}
    </div>
    {#if valid}
      <p class="number">{value}</p>
      <div>
        <h3>1. 一の位</h3>
        {#if multipleOf2Or5}2または5で割れるので合成数です。
        {:else}2でも5でも割り切れません。{/if}
      </div>
      <div>
        <h3>2. 各桁の和</h3>
        <p class="number">{Array.from(value).join(' + ')} = {sum}</p>
        <p>{sum % 3 === 0 ? '3で割り切れるので合成数です。' : '3では割り切れません。'}</p>
      </div>
      <div>
        <h3>3. 1001チェック</h3>
        <p>
          1001 = 7 × 11 × 13
          です。右から3桁ずつ区切って交互に足し引きすると、元の数との差は1001の倍数になります。
        </p>
        <p class="number">
          {check1001.formula} = {check1001.diff}
        </p>
        {#if divisors1001.length}<p>{divisors1001.join('・')}で割り切れるので合成数です。</p>
        {:else}<p>7・11・13は元の数の真の約数ではありません。</p>{/if}
      </div>
      <div>
        <h3>4. 2001チェック</h3>
        <p>2001 = 3 × 23 × 29 です。3の倍数は各桁の和で分かるので、ここでは23と29を調べます。</p>
        <p>
          下3桁の数を2倍して、左に残った数を引きます。差が23の倍数なら、元の数も23の倍数です。29でも同じです。
        </p>
        <p class="number">{check2001.formula} = {check2001.diff}</p>
        {#if divisors2001.length}<p>{divisors2001.join('・')}で割り切れるので合成数です。</p>
        {:else}<p>23・29は元の数の真の約数ではありません。</p>{/if}
      </div>
      {#if !multipleOf2Or5 && sum % 3 && !divisors1001.length && !divisors2001.length}
        <p>ここまでのチェックを通っても、ほかの素因数があるかもしれません。</p>
      {/if}
      <div><button class="primary" disabled={checking} onclick={check}>答えを確認</button></div>
      {#if result && result.number === value}
        <strong class:accent={result.prime}>{verdict(value, result.prime)}</strong>
        {#if !result.prime && result.factors}<span class="number">
            {factors(result.factors)}
          </span>{/if}
      {/if}
      {#if error}<p class="error">{error}</p>{/if}
    {:else}<p class="error">2〜22桁の整数を指定してください。Xと先頭の0は使えません。</p>{/if}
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

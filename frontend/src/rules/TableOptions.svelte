<script lang="ts">
  import type { Program } from './conditions'
  import {
    limits,
    operators,
    forbidden,
    visibility,
    candidates,
    openingText,
    maskText,
    type Limit,
  } from './table-options'
  export let program: Program
  function add() {
    program.limits = [
      ...(program.limits || []),
      { subject: 'hand', op: 'gte', value: 11, mask: 1, key: '' },
    ]
  }
  function change(rule: Limit, next: keyof typeof limits) {
    rule.subject = next
    if (limits[next][2] === 1) {
      rule.op = 'eq'
      rule.key = ''
      rule.value = 1
    } else {
      rule.op = 'gte'
      rule.value = next === 'hand' ? 11 : 1
    }
    program = program
  }
</script>

<details open={!!program.opening}>
  <summary>
    特定の席や前局の順位で配札を変える{#if program.opening}<small>
        　{openingText(program.opening)}
      </small>{/if}
  </summary>
  <div class="stack inner">
    <label class="check">
      <input
        type="checkbox"
        checked={!!program.opening}
        on:change={(e) =>
          (program.opening = e.currentTarget.checked
            ? {
                byRank: false,
                target: 1,
                first: false,
                noJoker: true,
                count: 2,
                targetKey: '',
                countKey: '',
              }
            : undefined)}
      />
      個別に配札する
    </label>
    {#if program.opening}
      <div class="row">
        <label class="field">
          対象を選ぶ
          <select bind:value={program.opening.byRank}>
            <option value={false}>席番号</option><option value={true}>前局の順位</option>
          </select>
        </label>
        <label class="field">
          {program.opening.byRank ? '前局の順位' : '席番号'}
          <input type="number" min="1" max="16" bind:value={program.opening.target} />
        </label>
        <label class="field">
          追加する枚数
          <input type="number" min="0" max="54" bind:value={program.opening.count} />
        </label>
      </div>
      <div class="row">
        <label class="check">
          <input type="checkbox" bind:checked={program.opening.noJoker} />Xを配らない
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={program.opening.first} />先手にする
        </label>
      </div>
      <small>
        {program.opening.byRank
          ? '前局がないときや指定順位がないときは通常どおりに配ります。'
          : '参加人数の範囲で選んでください。'} 札を追加するときは「すべて配る」を外してください。
      </small>
      <details>
        <summary>待合室で変更できるようにする</summary>
        <div class="row inner">
          <label class="field">
            対象の共有キー<input
              maxlength="48"
              placeholder="例　target"
              bind:value={program.opening.targetKey}
            />
          </label>
          <label class="field">
            追加枚数の共有キー<input
              maxlength="48"
              placeholder="例　extraCards"
              bind:value={program.opening.countKey}
            />
          </label>
        </div>
        <small>値を固定する項目のキーは空欄にします。</small>
      </details>
    {/if}
  </div>
</details>

<details open={!!program.limits?.length}>
  <summary>
    手番ごとに選べる操作を制限する{#if program.limits?.length}<small>
        　{program.limits.length}件
      </small>{/if}
  </summary>
  <div class="inner stack">
    <small>
      当てはまる禁止をすべて適用します。追加の操作を使う場合は、先に「対局開始時の設定」で有効にします。
    </small>
    {#if program.limits}
      {#each program.limits as limit, i}
        {@const [label, , max, unit] = limits[limit.subject]}
        <fieldset class="stack">
          <legend>制限 {i + 1}</legend>
          <div class="row">
            <select
              aria-label="制限の条件"
              value={limit.subject}
              on:change={(e) => change(limit, e.currentTarget.value as keyof typeof limits)}
            >
              {#each Object.entries(limits) as [id, entry]}<option value={id}>
                  {entry[0]}
                </option>{/each}
            </select>
            {#if max === 1}
              <select aria-label={label + 'かどうか'} bind:value={limit.value}>
                <option value={1}>のとき</option><option value={0}>でないとき</option>
              </select>
            {:else}
              <input
                type="number"
                aria-label={label + 'の値'}
                min={['turn', 'rank'].includes(limit.subject) ? 1 : 0}
                {max}
                bind:value={limit.value}
              />{unit}
              <select aria-label="数の比較" bind:value={limit.op}>
                {#each Object.entries(operators) as [id, title]}<option value={id}>
                    {title}
                  </option>{/each}
              </select>
            {/if}
          </div>
          {#if limit.subject === 'rank'}<small>前局の順位があるときだけ適用します。</small>{/if}
          <div class="row">
            {#each forbidden as [bit, title]}
              <label class="check">
                <input
                  type="checkbox"
                  checked={!!(bit & limit.mask)}
                  on:change={() => (limit.mask ^= bit)}
                />{title}を禁止
              </label>
            {/each}
          </div>
          <div class="spread">
            {#if max !== 1}
              <label class="field">
                待合室で変える共有キー（任意）
                <input maxlength="48" placeholder="例　handLimit" bind:value={limit.key} />
              </label>
            {/if}
            <button
              class="link"
              on:click={() => (program.limits = program.limits?.filter((_, j) => i !== j))}
            >
              この制限を外す
            </button>
          </div>
        </fieldset>
      {/each}
    {/if}
    {#if (program.limits?.length ?? 0) < 4}<div>
        <button on:click={add}>制限を追加</button>
      </div>{/if}
  </div>
</details>

<details open={!!program.mask}>
  <summary>
    手札を見せる範囲を変える{#if program.mask}<small>　{maskText(program.mask)}</small>{/if}
  </summary>
  <div class="inner stack">
    <label class="check">
      <input
        type="checkbox"
        checked={!!program.mask}
        on:change={(e) =>
          (program.mask = e.currentTarget.checked
            ? { seat: 1, players: 'all', audience: 'none' }
            : undefined)}
      />オープン戦で公開する手札を制限する
    </label>
    {#if program.mask}
      <div class="row">
        <label class="field">
          対局者からは
          <select bind:value={program.mask.players}>
            {#each Object.entries(visibility) as [id, title]}<option value={id}>
                {title}
              </option>{/each}
          </select>
        </label>
        <label class="field">
          観戦者からは
          <select bind:value={program.mask.audience}>
            {#each Object.entries(visibility) as [id, title]}{#if id !== 'team'}<option value={id}>
                  {title}
                </option>{/if}{/each}
          </select>
        </label>
        {#if [program.mask.players, program.mask.audience].includes('seat')}
          <label class="field">
            伏せる席<input type="number" min="1" max="16" bind:value={program.mask.seat} />
          </label>
        {/if}
      </div>
      <small>
        自分の手札は常に見えます。試し対局で手札を公開し、観戦者の視点からも確認できます。
      </small>
    {/if}
  </div>
</details>

<details open={!!program.suggestions}>
  <summary>
    botと検討の候補を増やす{#if program.suggestions}<small>
        　{candidates(program.suggestions).length}件
      </small>{/if}
  </summary>
  <div class="inner stack">
    <label class="field">
      候補にする札の並び
      <textarea
        rows="2"
        maxlength="128"
        placeholder="例　QK　A2A3　57　A729"
        bind:value={program.suggestions}></textarea>
    </label>
    <small>
      1〜8枚の札を空白やカンマで区切って8通りまで。1はA、10〜13はT・J・Q・Kを使います。手札から作れてルールで出せるかを調べた上で候補に加えます。必ずその手を指すわけではありません。
    </small>
  </div>
</details>

<style>
  .inner {
    padding: 12px 0;
    gap: 12px;
  }
  select,
  input {
    max-width: 100%;
  }
  input[type='number'] {
    width: 96px;
  }
  fieldset {
    gap: 12px;
    min-width: 0;
  }
  .field,
  .row {
    min-width: 0;
  }
</style>

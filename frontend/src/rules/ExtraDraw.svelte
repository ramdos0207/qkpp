<script lang="ts">
  import Condition from './Condition.svelte'
  import { term, type Program } from './conditions'
  import { recipients, recipientText } from './draw-for'
  export let program: Program
  let open = !!program.extra
  function change(enable: boolean) {
    if (enable)
      program.extra = { who: 'next', amount: 2, key: '', any: false, terms: [term('last')] }
    else delete program.extra
    program = program
  }
</script>

<details bind:open>
  <summary>
    ほかの人に札を引かせる{#if program.extra}<small>　{recipientText(program.extra)}</small>{/if}
  </summary>
  <div class="stack inner">
    <label class="check">
      <input
        type="checkbox"
        checked={!!program.extra}
        on:change={(e) => change(e.currentTarget.checked)}
      />追加ドローを使う
    </label>
    {#if program.extra}
      <small>
        出し札が受理されたときだけ、上の分岐とは別に判定します。手番の人や、すでに上がった人・退出した人は対象外です。
      </small>
      <div class="row">
        <label class="field">
          対象
          <select bind:value={program.extra.who}>
            {#each Object.entries(recipients) as [key, title]}<option value={key}>
                {title}
              </option>{/each}
          </select>
        </label>
        {#if program.extra.who !== 'cancel'}
          <label class="field">
            引く枚数
            <select bind:value={program.extra.amount}>
              {#each [1, 2, 3, 4] as n}<option value={n}>{n}枚</option>{/each}
            </select>
          </label>
        {/if}
      </div>
      {#if ['lowest', 'highest'].includes(program.extra.who)}
        <small>同じ枚数なら、札を出した後の進行方向で手番の人に近い人を選びます。</small>
      {/if}
      {#if program.extra.who !== 'cancel'}
        <label class="check">
          <input
            type="checkbox"
            checked={!!program.extra.key}
            on:change={(e) => {
              if (program.extra) program.extra.key = e.currentTarget.checked ? 'drawCount' : ''
            }}
          />待合室で枚数を変える
        </label>
        {#if program.extra.key}
          <label class="field">
            枚数の共有キー<input bind:value={program.extra.key} maxlength="48" />
          </label>
        {/if}
      {/if}
      <h4>追加ドローの条件</h4>
      {#if program.extra.terms.length > 1}
        <select aria-label="追加ドローの判定方法" bind:value={program.extra.any}>
          <option value={false}>すべての条件に合う</option>
          <option value={true}>どれか1つに合う</option>
        </select>
      {/if}
      {#each program.extra.terms as _, i}
        <Condition
          index={i + 1}
          bind:condition={program.extra.terms[i]}
          remove={() => {
            if (program.extra) program.extra.terms = program.extra.terms.filter((_, j) => j !== i)
          }}
        />
      {:else}
        <b>条件がないため、受理されたすべての手に適用します。</b>
      {/each}
      {#if program.extra.terms.length < 4}
        <div>
          <button
            type="button"
            on:click={() => {
              if (program.extra) program.extra.terms = [...program.extra.terms, term('played')]
            }}
          >
            引く条件を追加
          </button>
        </div>
      {/if}
      <small>
        同じ手で逆回りになれば、新しい向きで対象を選びます。複数の指定がある場合は最後に有効な指定を使います。引けない分は省きます。引いた人の手番のドローには影響しません。
      </small>
    {/if}
  </div>
</details>

<style>
  .inner {
    padding: 12px 0;
    gap: 12px;
  }
  .field {
    max-width: 100%;
  }
  .row {
    align-items: end;
  }
  small {
    font-weight: 400;
    font-size: var(--sm);
  }
</style>

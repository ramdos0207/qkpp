<script lang="ts">
  import { ArrowDown, ArrowUp, Copy, Trash2 } from 'lucide-svelte'
  import ExtraDraw from './ExtraDraw.svelte'
  import TableOptions from './TableOptions.svelte'
  import NextLead from './NextLead.svelte'
  import Condition from './Condition.svelte'
  import Decision from './Decision.svelte'
  import { systemRules } from './types'
  import { replacementExample } from './recipes'
  import {
    conditionTargets,
    branch,
    term,
    describeDecision,
    startOptions,
    type Program,
  } from './conditions'
  export let program: Program

  function move(from: number, to: number) {
    const updated = [...program.branches]
    updated.splice(to, 0, ...updated.splice(from, 1))
    program.branches = updated
  }
  function duplicate(i: number) {
    const updated = [...program.branches]
    updated.splice(i + 1, 0, structuredClone(updated[i]))
    program.branches = updated
  }
</script>

<div class="stack">
  <label class="field">
    適用する場所
    <select bind:value={program.replaces}>
      <option value={undefined}>基本ルールの判定後に追加</option>
      {#each conditionTargets as id}
        <option value={id}>{systemRules[id].name}を差し替え</option>
      {/each}
    </select>
  </label>
  {#if !program.replaces || program.onlyTable}
    <label class="check">
      <input
        type="checkbox"
        checked={!program.onlyTable}
        on:change={(e) => (program.onlyTable = !e.currentTarget.checked)}
      />出し札の条件と効果を設定する
    </label>
  {/if}
  {#if !program.onlyTable}
    {#if program.replaces}<p class="muted">{replacementExample(program.replaces)}</p>{:else}
      <p class="muted">札を出したとき、上から順に調べて最初に一致した条件の効果を使います。</p>{/if}
    {#each program.branches as block, i}
      <section class="stack">
        <div class="spread">
          <h3>分岐 <span class="num">{i + 1}</span></h3>
          <div class="row">
            {#if program.branches.length > 1}
              <button
                class="icon"
                disabled={!i}
                aria-label={'分岐' + (i + 1) + 'を上へ'}
                on:click={() => move(i, i - 1)}
              >
                <ArrowUp size={16} />
              </button>
              <button
                class="icon"
                disabled={i === program.branches.length - 1}
                aria-label={'分岐' + (i + 1) + 'を下へ'}
                on:click={() => move(i, i + 1)}
              >
                <ArrowDown size={16} />
              </button>
              <button
                class="icon"
                aria-label={'分岐' + (i + 1) + 'を削除'}
                on:click={() => (program.branches = program.branches.filter((_, j) => j !== i))}
              >
                <Trash2 size={16} />
              </button>
            {/if}
            {#if program.branches.length < 5}
              <button
                title="分岐を複製"
                aria-label={'分岐' + (i + 1) + 'を複製'}
                class="icon"
                on:click={() => duplicate(i)}
              >
                <Copy size={16} />
              </button>
            {/if}
          </div>
        </div>
        {#if block.terms.length > 1}
          <select aria-label={'分岐' + (i + 1) + 'の判定方法'} bind:value={block.any}>
            <option value={false}>すべての条件に合う</option>
            <option value={true}>どれか1つに合う</option>
          </select>
        {/if}
        {#each block.terms as _, j}
          <Condition
            index={j + 1}
            bind:condition={block.terms[j]}
            remove={block.terms.length > 1
              ? () => (block.terms = block.terms.filter((_, k) => k !== j))
              : undefined}
          />
        {/each}
        {#if block.terms.length < 4}
          <div>
            <button on:click={() => (block.terms = [...block.terms, term()])}>条件を追加</button>
          </div>
        {/if}
        <Decision bind:outcome={block.then} label="一致したら" />
      </section>
    {/each}
    {#if program.branches.length < 5}
      <div>
        <button on:click={() => (program.branches = [...program.branches, branch('prime', 0)])}>
          別の場合を追加
        </button>
      </div>
    {/if}
    <details>
      <summary>
        どれにも一致しないとき　<small class="muted">{describeDecision(program.otherwise)}</small>
      </summary>
      <div class="inner"><Decision bind:outcome={program.otherwise} label="それ以外は" /></div>
    </details>
  {:else}
    <small>
      札を出したときの判定は引き継ぎます。配札や操作の変更だけでも名前を付けて使えます。
    </small>
  {/if}
  {#if !program.replaces || program.extra}<ExtraDraw bind:program />{/if}
  <details open={!!program.setup || program.penalty >= 0}>
    <summary>対局開始時の設定{program.replaces ? '' : '・誤宣言の枚数'}</summary>
    <div class="inner stack">
      <div class="row">
        {#each startOptions as [bit, name]}
          <label class="check">
            <input
              type="checkbox"
              checked={!!(program.setup & bit)}
              on:change={() => (program.setup ^= bit)}
            />{name}
          </label>
        {/each}
      </div>
      {#if !program.replaces}
        <label class="field">
          誤宣言で引く枚数
          <input type="number" min="-1" max="54" bind:value={program.penalty} />
          <small class="muted">-1で直前の設定を引き継ぎます。</small>
        </label>
      {:else if program.penalty !== -1}
        <small class="error">
          差し替えでは誤宣言で引く枚数を指定できません。追加ルールに戻すか、枚数の設定を外してください。
        </small>
        <div><button on:click={() => (program.penalty = -1)}>枚数の設定を外す</button></div>
      {/if}
      {#if program.setup & 4}<small class="muted">
          チーム戦には4人が必要です。席1と3、席2と4が味方です。
        </small>{/if}
    </div>
  </details>
  {#if !program.replaces || program.lead}<NextLead bind:program />{/if}
  <TableOptions bind:program />
</div>

<style>
  section {
    padding: 16px;
    background: var(--surface);
    border-radius: var(--large-radius);
  }
  .inner {
    padding: 12px 0;
  }
  small,
  .muted {
    font-size: var(--sm);
    font-weight: 400;
  }
  h3 {
    color: var(--accent);
  }
</style>

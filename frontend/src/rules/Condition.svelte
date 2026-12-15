<script lang="ts">
  import { Trash2 } from 'lucide-svelte'
  import { ranks, groups, subjects, topics, term, type Topic, type Term } from './conditions'

  export let condition: Term
  export let index: number
  export let remove: (() => void) | undefined
  $: spec = subjects[condition.topic]
  function expose() {
    if (condition.key) condition.key = ''
    else
      condition.key =
        condition.topic + '_' + crypto.getRandomValues(new Uint32Array(1))[0].toString(16)
  }
</script>

<div class="clause">
  <div class="row">
    <select
      class="topic"
      aria-label={'条件' + index}
      value={condition.topic}
      on:change={(e) => (condition = term(e.currentTarget.value as Topic))}
    >
      {#each groups as group}
        <optgroup label={group}>
          {#each topics as topic}
            {#if subjects[topic].group === group}
              <option value={topic}>{subjects[topic].label}</option>
            {/if}
          {/each}
        </optgroup>
      {/each}
    </select>
    {#if spec.expr.includes('@')}
      <select
        aria-label="何手前の出し札"
        value={condition.past ?? 0}
        on:change={(e) => (condition.past = Number(e.currentTarget.value))}
      >
        {#each Array(8) as _, i}<option value={i}>{i + 1}手前</option>{/each}
      </select>
    {/if}
    {#if spec.kind === 'integer'}
      <input
        class="value num"
        type="number"
        aria-label={spec.label + 'の条件値'}
        min={spec.min ?? 0}
        max={spec.max ?? 128}
        bind:value={condition.value}
      />
    {:else if spec.kind === 'suit'}
      <select class="suits" aria-label="スート" bind:value={condition.value}>
        {#each ['♠ スペード', '♥ ハート', '♦ ダイヤ', '♣ クラブ'] as suit, i}
          <option value={i + 1}>{suit}</option>
        {/each}
      </select>
    {:else if spec.kind === 'list'}
      <input
        class="sequence number"
        aria-label="札の並び"
        spellcheck="false"
        maxlength="16"
        placeholder="QK"
        value={condition.cards}
        on:input={(e) =>
          (condition.cards = e.currentTarget.value.toUpperCase().replaceAll('1', 'A'))}
      />
    {/if}
    <select aria-label={'条件' + index + 'の比較'} class="comparison" bind:value={condition.op}>
      {#if spec.kind === 'integer'}
        <option value="eq">ちょうど</option><option value="gte">以上</option><option value="lte">
          以下
        </option><option value="ne">以外</option>
      {:else}
        <option value="eq">のとき</option><option value="ne">以外</option>
      {/if}
    </select>
    {#if remove}
      <button class="icon" aria-label={'条件' + index + 'を削除'} on:click={remove}>
        <Trash2 size={16} />
      </button>
    {/if}
  </div>
  {#if spec.group === '出し札の履歴'}
    <small class="muted">
      受理された札だけを数えます。指定した手がないときは条件を満たしません。
    </small>
  {/if}
  {#if spec.kind === 'cards'}
    <div class="ranks" role="group" aria-label={spec.label}>
      {#each Array.from(ranks) as rank, i}
        <button
          aria-pressed={!!(condition.value & (1 << i))}
          on:click={() => (condition.value ^= 1 << i)}
        >
          {rank}
        </button>
      {/each}
    </div>
  {:else if spec.kind === 'list'}
    <small class="muted">A〜K、Xで左から順に指定します。1729はA729です。</small>
  {:else if condition.topic === 'unitsMismatch'}
    <small class="muted">
      10進数の式だけが対象です。指数とXの宣言を反映して計算します。一の位が合っても、式全体が正しいとは限りません。
    </small>
  {:else if condition.topic === 'number' || condition.topic === 'fieldValue'}
    <small class="muted">2147483647を超える数やXの1枚出しでは一致しません。</small>
  {:else if condition.topic === 'twin'}
    <small class="muted">差が2の素数があるか、128ビットの範囲で調べます。</small>
  {/if}
  {#if ['integer', 'list', 'cards'].includes(spec.kind)}
    <label class="check">
      <input type="checkbox" checked={!!condition.key} on:change={expose} />
      待合室で値を変えられるようにする
    </label>
    {#if condition.key}
      <details>
        <summary>共有キー</summary>
        <label class="field">
          <input
            aria-label="共有キー"
            maxlength="48"
            value={condition.key}
            on:change={(e) => (condition.key = e.currentTarget.value.trim() || condition.key)}
          />
          <small class="muted">ほかの条件と同じキーにすると、両方の値を同時に変更できます。</small>
        </label>
      </details>
    {/if}
  {/if}
</div>

<style>
  .clause {
    display: grid;
    gap: 8px;
    font-size: var(--sm);
    min-width: 0;
  }
  :global(.clause) + .clause {
    padding-top: 16px;
    border-top: 2px solid var(--line);
  }
  .topic {
    flex: 2 1 192px;
  }
  .value {
    flex: 1 0 96px;
    max-width: 160px;
  }
  .sequence,
  .suits {
    flex: 1 0 132px;
    max-width: 200px;
  }
  .comparison {
    flex: 0 0 116px;
  }
  .ranks {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(36px, 1fr));
    gap: 4px;
  }
  .ranks button {
    padding: 4px;
    font-size: var(--md);
  }
  .ranks button[aria-pressed='true'] {
    color: var(--on-accent);
    border-color: var(--accent-fill);
    background: var(--accent-fill);
  }
  label.check {
    min-height: 32px;
  }
  summary {
    color: var(--muted);
  }
  details label {
    padding-top: 8px;
  }
  @media (max-width: 767px) {
    .topic {
      flex-basis: 100%;
    }
    .ranks {
      grid-template-columns: repeat(7, minmax(0, 1fr));
    }
    .sequence,
    .suits {
      flex-basis: 104px;
    }
  }
</style>

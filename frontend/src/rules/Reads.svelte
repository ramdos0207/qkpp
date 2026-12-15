<script lang="ts">
  import { slots } from './slots'
  import type { Module } from './types'
  import type { Reading } from './compiler'
  export let record: Reading
  export let part: Module | undefined = undefined
  export let hook = ''
  const hooks: Record<string, string> = {
    setup: '配札の判定',
    policy: '進行の判定',
    forbid: '操作の制限',
    conceal: '対局者の視点',
    'conceal(spectator)': '観戦者の視点',
  }
  function explain(text: string, owner: Module | undefined, fn: string) {
    const match = /^(\w+)\((-?\d+)/.exec(text)
    if (!match) return ''
    const i = Number(match[2])
    switch (match[1]) {
      case 'param':
      case 'card':
        return owner?.params[i]?.key || 'パラメーター'
      case 'primeOffset':
        return '出した数に加算して素数判定'
      case 'prime':
        return '素数判定'
      case 'get':
        if (i === 0 && fn === 'forbid') return '手番の人の手札枚数'
        if (i === 27 && fn === 'policy') return '質問番号'
        if (i === 28 && fn === 'policy') return '判定の引数'
        return slots[i] || ''
    }
    return ''
  }
</script>

{#if record.reads?.length}
  <details class="reads">
    <summary>
      {hook ? (hooks[hook] || hook) + 'で' : ''}読み取った値　{record.reads
        .length}件{record.readsTruncated ? '以上' : ''}
    </summary>
    {#each record.reads as read}
      <div>
        <code>{read}</code>
        <small>{explain(read, part, hook)}</small>
      </div>
    {/each}
    {#if record.readsTruncated}<small>
        重複を除いた最初の{record.reads.length}件を表示しています。
      </small>{/if}
  </details>
{/if}

<style>
  .reads {
    margin-block: 8px;
    font-size: var(--sm);
  }
  div {
    display: flex;
    align-items: baseline;
    gap: 4px 12px;
    flex-wrap: wrap;
    border-bottom: 2px solid var(--line);
    padding: 4px 0;
  }
  code {
    font-size: var(--sm);
    letter-spacing: 0;
    overflow-wrap: anywhere;
  }
  summary {
    cursor: pointer;
  }
</style>

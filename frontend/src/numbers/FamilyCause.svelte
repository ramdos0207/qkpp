<script lang="ts">
  import { onMount } from 'svelte'
  import { compute } from './compute'
  import { factors } from './notation'
  import { explanation, type Member } from './families'
  export let member: Pick<Member, 'number' | 'prime'>
  const reason = explanation(member)
  let detail = ''
  onMount(async () => {
    if (reason || member.prime) return
    try {
      const result = await compute({ op: 'number', input: member.number })
      detail = result.factors?.length
        ? result.number + ' = ' + factors(result.factors)
        : '分解の途中で計算の上限に達しました。'
    } catch (e) {
      detail = (e as Error).message
    }
  })
</script>

{#if reason}<span>{reason}</span>
{:else if detail}<span class="number">{detail}</span>
{:else}<span>素因数を調べています。</span>{/if}

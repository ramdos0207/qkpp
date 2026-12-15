<script lang="ts">
  import { me, toast } from '../app'
  import { digits } from './notation'
  import { addPractice, readPractice, practiceToken } from './practice'
  export let input: string
  export let showNumber = false

  $: token = practiceToken(input)
  $: value = digits(token)
  $: list = readPractice($me.id)
  $: known = list.some((v) => digits(v) === value)
  function add() {
    try {
      list = addPractice($me.id, token)
      toast(value + 'をこの端末の暗記リストに追加しました。')
    } catch (e) {
      toast((e as Error).message, true)
      list = readPractice($me.id)
    }
  }
</script>

{#if token}
  {#if known}
    <a href="#/learn/drill/personal" class="number">
      {showNumber ? value + 'を練習' : '暗記リストを開く'}
    </a>
  {:else}
    <button class="number" title="この端末の暗記リストに追加" on:click={add}>
      {showNumber ? value + 'を追加' : '暗記リストに追加'}
    </button>
  {/if}
{/if}

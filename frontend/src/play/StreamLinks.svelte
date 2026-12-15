<script lang="ts">
  import { streamPath } from './broadcast'
  import type { Config } from './api'
  import Share from './Share.svelte'

  export let id: string
  export let access: Config['access']
  export let accessKey: string
  let anonymous = false
  let hideHands = false
  let recent = 0
  $: path = streamPath(id, accessKey, anonymous, hideHands, recent)
</script>

<details>
  <summary>観戦・配信リンク</summary>
  <div class="links stack">
    {#if accessKey}
      <small class="warning">
        どちらのリンクにも招待鍵が含まれます。配信にURLを映さないでください。
      </small>
    {:else if access === 'private'}
      <small class="muted">招待鍵のないリンクです。招待を受けたアカウントで開いてください。</small>
    {:else if access === 'club'}
      <small class="muted">
        クラブ限定の卓です。配信側でも所属メンバーとしてログインしてください。
      </small>
    {/if}
    <Share path={'/watch/' + id + (accessKey ? '/' + accessKey : '')} label="観戦リンク" />
    <hr />
    <h3>配信用画面の表示</h3>
    <label class="check">
      <input type="checkbox" bind:checked={anonymous} />名前とアイコンを伏せる
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={hideHands} />オープン戦の手札を隠す
    </label>
    <label class="field">
      配信に載せる数譜
      <select bind:value={recent}>
        <option value={0}>表示しない</option>
        <option value={3}>直近3手</option>
        <option value={5}>直近5手</option>
      </select>
    </label>
    <small class="muted">
      設定を変えたら配信用リンクを取り直してください。通常の観戦画面や閲覧権限は変わりません。
    </small>
    <Share {path} label="配信用リンク" />
    <a href={'#' + path} target="_blank" rel="noopener">配信用画面を開く</a>
  </div>
</details>

<style>
  .links {
    margin-top: 12px;
    gap: 8px;
  }
  h3 {
    font-size: var(--md);
  }
</style>

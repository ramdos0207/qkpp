<script lang="ts">
  import { online, toast } from '../app'
  import { copyToClipboard } from '../browser'
  import { audiences } from './live-screen'
  import type { Audience } from './board'

  export let audience: Audience
  export let key: string
  export let shareUrl: string
  export let sharing: boolean
  export let share: () => void

  async function copyLink() {
    if (await copyToClipboard(shareUrl)) toast('リンクをコピーしました。')
    else toast('リンクを選択してコピーしてください。', true)
  }
</script>

<section class="stack">
  <h2>画面をミラーリング</h2>
  <div class="stack panel">
    <p>
      <strong>{audiences[audience]}</strong>　リンクを知っている人に共有します。{$online
        ? ''
        : '通信がない間はこの端末の別タブで開けます。'}
    </p>
    <div>
      {#if audience === 'analysis'}
        <p class="warning">
          配札と手順をサーバーで分析し、推定勝率と候補手を共有します。競技者には見せないでください。
        </p>
      {/if}
      {#if key}<small>共有範囲を変えるには共有を停止して設定に戻ってください。</small>{/if}
      <button on:click={share} disabled={sharing}>{key ? '共有を停止' : 'リンクを作る'}</button>
    </div>
    {#if shareUrl}
      <a href={shareUrl} target="_blank" rel="noreferrer">{shareUrl}</a>
      <div>
        <button on:click={copyLink}>リンクをコピー</button>
      </div>
    {/if}
  </div>
</section>

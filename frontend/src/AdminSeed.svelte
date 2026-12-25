<script lang="ts">
  import { online } from './app'
  import { profiles } from './play/bots'
  import { mutate, query } from './query'
  import { presets } from './rules/types'

  const handles = ['alpha', 'beta', 'gamma', 'delta', 'epsilon']
  type Progress = { running: boolean; completed: number; total: number; error: string | null }
  const status = query<Progress>('admin.seedStatus')
  let starting = $state(false)
  const progress = $derived($status.data)
  const saved = $derived(progress && !progress.running && progress.completed === progress.total)
  $effect(() => {
    if (progress || $status.error) starting = false
  })

  async function seed() {
    starting = true
    if (!(await mutate('admin.seed'))) starting = false
  }
</script>

<p>
  公式ルール{Object.keys(presets)
    .length}種類で、2人戦を全10組で1局ずつ、5人戦を全員で1局ずつ行います。
  {#if progress}合計{progress.total}局の公開レート戦です。{/if}
</p>
<div class="panel stack">
  {#each handles as handle, i}
    <div class="spread">
      {#if saved}
        <a href={'#/user/' + handle}>@{handle}</a>
      {:else}
        <strong>@{handle}</strong>
      {/if}
      <span>{profiles[i].name}</span>
    </div>
  {/each}
</div>
{#if !saved}
  <p>
    未登録のユーザーIDだけを作成します。<strong>
      既存のユーザーにも対局履歴、レート、図鑑、実績が反映されます。
    </strong>
  </p>
{/if}
<div class="row">
  <button
    class="primary"
    onclick={seed}
    disabled={!$online || !progress || starting || progress.running || saved}
  >
    初期データをシード
  </button>
  {#if saved}<a href="#/history/all">対局履歴を見る</a>{/if}
</div>
{#if $status.error || progress?.error}
  <p class="error" role="alert">{$status.error || progress?.error}</p>
{/if}
<div role="status">
  {#if progress?.running}
    {#if progress.completed === progress.total}
      全{progress.total}局を保存しています。
    {:else}
      対局中　<span class="num">{progress.completed} / {progress.total}局</span>
    {/if}
  {:else if saved && progress}
    全{progress.total}局を保存しました。
  {:else if starting}
    対局を準備しています。
  {/if}
</div>

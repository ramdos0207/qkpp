<script lang="ts">
  import { BookmarkPlus, X } from '@lucide/svelte'
  import { prefs } from '../app'
  import { hasRule, type Settings } from '../rules/types'

  interface Props {
    settings: Settings
    symbolsOnly: boolean
    allowFactors: boolean
    drawEnabled: boolean
    planKey: boolean
    jokerKey: boolean
  }

  let { settings, symbolsOnly, allowFactors, drawEnabled, planKey, jokerKey }: Props = $props()

  let dialog = $state<HTMLDialogElement>()!

  export function open() {
    dialog?.showModal()
  }
</script>

<dialog closedby="any" bind:this={dialog} aria-label="手札の操作">
  <div class="stack">
    <div class="spread">
      <h2>手札の操作</h2>
      <button class="icon" aria-label="閉じる" onclick={() => dialog.close()}>
        <X size={20} />
      </button>
    </div>
    <p>札を押すと選択、もう一度押すと解除します。相手の手番中も出す札を用意できます。</p>
    <p>
      手札の印は <b>引</b>（ドロー）・<b>罰</b>（誤宣言）・<b>控</b>（控え番号）です。 「{allowFactors
        ? '札と式を編集'
        : '選んだ札を編集'}」で並びや記号を調整できます。
    </p>
    {#if !symbolsOnly}
      <details>
        <summary>数の作り方</summary>
        <div class="stack notes">
          <p>
            A=1、T=10、J=11、Q=12、K=13 です。{#if settings.base === 10}Q、Kの順なら
              <b class="num">
                1213
              </b>（2枚出し）になります。{:else}各札を{settings.base}進数で表してつなぎます。{/if}
          </p>
          <p>
            {#if hasRule(settings, 'jokerCut')}Xの1枚出しで場が流れます（3回連続は失格）。{/if}他の札と使うXは0〜13を宣言します（先頭0は不可）。
          </p>
          {#if allowFactors && settings.base === 10}
            <p>
              6を選んで「分解する」を押し、2、×、3を選ぶと <b class="num">6 = 2 × 3</b> です。
            </p>
          {/if}
          <a href="#/learn/tutorial" target="_blank" rel="noopener">標準ルールの遊び方を試す</a>
        </div>
      </details>
    {/if}
    <p>
      <BookmarkPlus size={16} aria-hidden="true" />「手を控える」で考え中の手を3つまで保持できます。
      「並べ替え」は移動元と移動先の順に選びます{#if $prefs.dragSort}（ドラッグ対応）{/if}。
    </p>
    {#if allowFactors}
      <p>
        合成数出しは「分解する」から「×」「指数」で式を作ります。右辺の因数は並べ替えや削除ができます{#if $prefs.keys}（Alt+Shift+左右キーも可）{/if}。
      </p>
    {/if}
    {#if $prefs.keys}
      <dl>
        <dt>札</dt>
        <dd>A〜K、1〜9、0またはT、X</dd>
        <dt>
          出す / パス{#if drawEnabled}
            / 引く{/if}
        </dt>
        <dd>
          {$prefs.playKey} / {$prefs.passKey}{#if drawEnabled}
            / {$prefs.drawKey}{/if}
        </dd>
        <dt>解除</dt>
        <dd>Backspaceで末尾、Escで全解除</dd>
        <dt>選択を戻す</dt>
        <dd>Ctrl+Z（Shift併用でやり直し、Macは⌘）</dd>
        {#if planKey}
          <dt>控え</dt>
          <dd>Bで控える、Shift+Bで順に戻す</dd>
        {/if}
        {#if jokerKey && !symbolsOnly}
          <dt>Xの宣言</dt>
          <dd>Vの後に0〜9・A・T・J・Q・K</dd>
        {/if}
        <dt>並べ替え</dt>
        <dd>Alt+矢印キー、Alt+Home、Alt+End</dd>
      </dl>
    {/if}
    <a href="#/settings" target="_blank" rel="noopener">環境設定でキーや確認方法を変更</a>
  </div>
</dialog>

<style>
  .notes {
    margin-top: 8px;
  }
  dl {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 4px 16px;
    font-size: var(--sm);
  }
  dt {
    font-weight: 700;
  }
</style>

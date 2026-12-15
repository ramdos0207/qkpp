<script lang="ts">
  import type { Param } from './types'
  export let params: Param[]
  const kinds = {
    integer: '整数',
    boolean: 'オン・オフ',
    choice: '単一選択',
    multiple: '複数選択',
    cards: '札の種類',
    list: '札のリスト',
  }
  function add() {
    params = [
      ...params,
      {
        key: 'key' + params.length,
        description: '設定' + (params.length + 1),
        kind: 'integer',
        default: 3,
        min: 1,
        max: 54,
      },
    ]
  }
  function kind(i: number, k: Param['kind']) {
    params[i] = {
      ...params[i],
      kind: k,
      default: k === 'integer' ? 3 : 0,
      list: k === 'list' ? '2,3,5,7' : undefined,
      options: k === 'choice' || k === 'multiple' ? ['選択肢1', '選択肢2'] : [],
    }
  }
</script>

<div class="stack">
  {#each params as p, i}
    <div class="panel stack">
      <div class="spread">
        <strong class="num">param({i})</strong>
        <button on:click={() => (params = params.filter((_, j) => i !== j))}>削除</button>
      </div>
      <div class="form-grid">
        <label class="field">共有キー<input bind:value={p.key} maxlength="48" /></label>
        <label class="field">説明<input bind:value={p.description} maxlength="80" /></label>
        <label class="field">
          型
          <select value={p.kind} on:change={(e) => kind(i, e.currentTarget.value as Param['kind'])}>
            {#each Object.entries(kinds) as [id, label]}<option value={id}>{label}</option>{/each}
          </select>
        </label>
        {#if p.kind === 'integer'}
          <label class="field">最小値<input type="number" bind:value={p.min} /></label>
          <label class="field">最大値<input type="number" bind:value={p.max} /></label>
          <label class="field">
            既定値<input type="number" min={p.min} max={p.max} bind:value={p.default} />
          </label>
        {:else if p.kind === 'list'}
          <label class="field">
            既定の札のリスト<input bind:value={p.list} spellcheck="false" maxlength="2048" />
            <small class="muted">
              4*A でAを4枚指定。共有キーを deck にすると配札用のリストと共通です。
            </small>
          </label>
        {:else if p.kind === 'boolean'}
          <label class="check">
            <input
              type="checkbox"
              checked={!!p.default}
              on:change={(e) => (p.default = Number(e.currentTarget.checked))}
            />既定でオン
          </label>
        {:else}
          {#if p.kind !== 'cards'}
            <label class="field">
              選択肢（カンマ区切り）
              <input
                value={p.options?.join(',')}
                on:change={(e) => {
                  p.options = e.currentTarget.value.split(',').map((s) => s.trim())
                  p.default = 0
                }}
              />
            </label>
          {/if}
          {#if p.kind === 'choice'}
            <label class="field">
              既定値
              <select bind:value={p.default}>
                {#each p.options || [] as label, j}<option value={j}>{label}</option>{/each}
              </select>
            </label>
          {:else}
            <fieldset>
              <legend>既定値</legend>
              <div class="row">
                {#each p.kind === 'cards' ? Array.from('A23456789TJQKX') : p.options || [] as label, j}
                  <label class="check">
                    <input
                      type="checkbox"
                      checked={!!(p.default & (1 << j))}
                      on:change={() => (p.default ^= 1 << j)}
                    />{label}
                  </label>
                {/each}
              </div>
            </fieldset>
          {/if}
        {/if}
      </div>
    </div>
  {/each}
  {#if params.length < 8}<div><button on:click={add}>設定項目を追加</button></div>{/if}
</div>

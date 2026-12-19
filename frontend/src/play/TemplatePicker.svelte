<script lang="ts">
  import { ChevronDown, ChevronUp } from 'lucide-svelte'
  import { me } from '../app'
  import { query } from '../query'
  import { hasRule, modified, openHandsLabel, presetLabel } from '../rules/types'
  import {
    accessLabels,
    clockLabel,
    matchesTemplate,
    templateBot,
    templateEnabled,
    type Template,
  } from './api'
  import RuleGuide from './RuleGuide.svelte'

  export let alone: boolean
  export let disabled: boolean
  export let loadRules: (item: Template) => void
  export let apply: (item: Template) => void

  let request = query<Template[]>('play.templates')
  let selected: string | undefined
  let preview: Template | undefined
  let search = ''
  $: templates = ($request.data ?? []).filter(templateEnabled)
  $: items = templates.filter((t) => matchesTemplate(t, search)).reverse()

  function first(t: Template) {
    const seat = t.config.first
    const priority =
      !t.eventBundle && hasRule(t.config.settings, 'diamondStart') ? 'ダイヤの3優先・' : ''
    return (
      priority +
      (seat === null || seat > t.bots.length ? 'ランダム' : seat === 0 ? '自分' : seat + 1 + '席')
    )
  }
</script>

{#if $request.error}
  <div class="row">
    <p class="error" role="alert">{$request.error}</p>
    <button on:click={() => (request = query<Template[]>('play.templates'))}>再読み込み</button>
  </div>
{:else if !$request.data}
  <p class="empty" role="status">テンプレートを読み込んでいます。</p>
{:else if !templates.length}
  <p class="panel empty">
    保存したテンプレートはありません。待合室や対局結果の「部屋テンプレートに保存」から登録できます。
  </p>
{:else}
  <div class="stack">
    {#if templates.length > 4 || search}
      <input
        type="search"
        aria-label="テンプレートを絞り込み"
        placeholder="名前・ルール・botで検索"
        bind:value={search}
      />
    {/if}
    {#if !alone}
      <small class="muted">ほかの参加者がいるため、ルールだけ読み込めます。</small>
    {/if}
    {#each items as t (t.id)}
      {@const cfg = t.config}
      {@const open = selected === undefined ? items.length === 1 : selected === t.id}
      <article class:open aria-label={t.name}>
        <button class="summary" aria-expanded={open} on:click={() => (selected = open ? '' : t.id)}>
          <span>
            <b>{t.name}</b>
            <small class="muted">
              {t.eventBundle?.preset.name ?? presetLabel(cfg.settings)}{!t.eventBundle &&
              modified(cfg.settings)
                ? '（変更あり）'
                : ''}
              ・ {accessLabels[cfg.access]} ・ {clockLabel(cfg.clock)} ・ bot {t.bots.length}人
            </small>
          </span>
          {#if open}<ChevronUp size={20} />{:else}<ChevronDown size={20} />{/if}
        </button>
        {#if open}
          <div class="stack preview">
            <dl>
              <dt>部屋名</dt>
              <dd>{cfg.title || $me.name + 'の部屋'}</dd>
              {#if cfg.access === 'club'}
                <dt>クラブ</dt>
                <dd>{$me.clubs.find((c) => c.id === cfg.club)?.name ?? '所属していないクラブ'}</dd>
              {/if}
              <dt>定員</dt>
              <dd>{cfg.capacity ? cfg.capacity + '人' : '最大16人'}</dd>
              <dt>先手</dt>
              <dd>{first(t)}</dd>
              <dt>レート戦</dt>
              <dd>{cfg.ranked ? 'あり' : 'なし'}</dd>
              <dt>手札の公開範囲</dt>
              <dd>
                {!t.eventBundle && cfg.settings.openHands
                  ? openHandsLabel
                  : cfg.spectatorHands
                    ? '観戦者に公開'
                    : 'なし'}
              </dd>
              {#if t.bots.length}<dt>bot</dt>
                <dd>{t.bots.map((_, i) => templateBot(t, i)).join('、')}</dd>{/if}
            </dl>
            <div>
              <button class="link" aria-haspopup="dialog" on:click={() => (preview = t)}>
                ルールの詳細
              </button>
            </div>
            <div class="row choices">
              <button {disabled} on:click={() => loadRules(t)}>ルールだけ読み込む</button>
              {#if alone}<button class="primary" {disabled} on:click={() => apply(t)}>
                  すべて適用
                </button>{/if}
            </div>
            <small class="muted">
              ルールだけ読み込むと、部屋名や時計、参加者を保ったまま保存前に確認できます。
            </small>
            {#if alone}
              <small class="warning">
                すべて適用すると、部屋の設定・bot・招待リンクが置き換わり、チャット履歴が消えます。
              </small>
            {/if}
          </div>
        {/if}
      </article>
    {:else}
      <p class="empty" role="status">一致するテンプレートがありません。検索語を変えてください。</p>
    {/each}
  </div>
{/if}
{#if preview}
  <RuleGuide
    settings={preview.config.settings}
    event={preview.eventBundle?.preset}
    title={preview.name}
    close={() => (preview = undefined)}
  />
{/if}

<style>
  article {
    border-radius: var(--large-radius);
    background: var(--surface);
  }
  .summary {
    padding: 16px;
    width: 100%;
    justify-content: space-between;
    text-align: start;
    background: none;
    border-radius: inherit;
    border: 2px solid transparent;
    font-size: var(--md);
  }
  .open b {
    color: var(--accent);
  }
  small {
    display: block;
    font-weight: 400;
    line-height: 1.7;
  }
  .preview {
    gap: 8px;
    padding: 0 16px 16px;
  }
  dl {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 4px 16px;
    font-size: var(--sm);
  }
  dt {
    color: var(--muted);
  }
  .choices {
    padding-top: 8px;
  }
  @media (max-width: 767px) {
    .choices button {
      flex-grow: 1;
    }
  }
</style>

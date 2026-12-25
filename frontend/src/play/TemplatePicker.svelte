<script lang="ts">
  import { ChevronDown, ChevronUp } from '@lucide/svelte'
  import { me } from '../app'
  import { query } from '../query'
  import { hasRule, modified, openHandsLabel, presetLabel } from '../rules/types'
  import { accessLabels, clockLabel, matchesTemplate, templateBot, type Template } from './api'
  import RuleGuide from './RuleGuide.svelte'

  interface Props {
    alone?: boolean
    disabled: boolean
    loadRules: (item: Template) => void
    apply?: (item: Template) => void
  }

  let { alone, disabled, loadRules, apply }: Props = $props()

  let request = $state(query<Template[]>('play.templates'))
  let selected = $state<string>()
  let preview = $state<Template>()
  let search = $state('')
  const templates = $derived($request.data ?? [])
  const items = $derived(templates.filter((t) => matchesTemplate(t, search)).reverse())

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
    <button onclick={() => (request = query<Template[]>('play.templates'))}>再読み込み</button>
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
    {#if apply && !alone}
      <small class="muted">ほかの参加者がいるため、ルールだけ読み込めます。</small>
    {/if}
    {#each items as t (t.id)}
      {@const cfg = t.config}
      {@const open = selected === t.id}
      <article class:open aria-label={t.name}>
        <button class="summary" aria-expanded={open} onclick={() => (selected = open ? '' : t.id)}>
          <span>
            <b>{t.name}</b>
            <small class="muted">
              {t.eventBundle?.preset.name ?? presetLabel(cfg.settings)}{!t.eventBundle &&
              modified(cfg.settings)
                ? '（改変あり）'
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
              <button class="link" aria-haspopup="dialog" onclick={() => (preview = t)}>
                ルールの詳細
              </button>
            </div>
            <div class="row choices">
              <button {disabled} onclick={() => loadRules(t)}>ルールだけ読み込む</button>
              {#if alone && apply}<button class="primary" {disabled} onclick={() => apply?.(t)}>
                  すべて適用
                </button>{/if}
            </div>
          </div>
        {/if}
      </article>
    {:else}
      <p class="empty" role="status">一致するテンプレートがありません。</p>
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

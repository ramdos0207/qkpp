<script lang="ts">
  import { call, online } from '../app'
  import { query } from '../query'
  import { openHandsLabel, presetLabel } from '../rules/types'
  import {
    accessLabels,
    clockLabel,
    matchesTemplate,
    create,
    startTemplate,
    type Template,
  } from './api'
  import { seating } from './setup'

  interface Props {
    busy: boolean
    run: (action: () => Promise<unknown>) => Promise<void>
    inspectTemplate: (template: Template) => void
  }

  let { busy, run, inspectTemplate }: Props = $props()

  let request = $state(query<Template[]>('play.templates'))
  function refresh() {
    request = query<Template[]>('play.templates')
  }
  const templates = $derived($request.data ?? [])
  let templateSearch = $state('')
  const matchingTemplates = $derived(templates.filter((t) => matchesTemplate(t, templateSearch)))
  function quickTemplate(t: Template) {
    const cfg = t.config
    return (
      t.bots.length > 0 &&
      !cfg.ranked &&
      cfg.clock.mode !== 'correspondence' &&
      (cfg.first === null || cfg.first <= t.bots.length) &&
      !seating(cfg.settings, t.bots.length + 1).warning
    )
  }
  async function remove(t: Template) {
    if (!confirm('「' + t.name + '」をテンプレートから削除しますか？')) return
    await call('play.deleteTemplate', { template: t.id })
    refresh()
  }
</script>

<div class="page">
  <div class="spread">
    <h1>部屋テンプレート</h1>
    <a href="#/play">対局ロビーへ</a>
  </div>
  {#if $request.error}
    <div class="row">
      <span class="error">{$request.error}</span>
      <button onclick={refresh}>再読み込み</button>
    </div>
  {:else if !$request.data}
    <p class="empty">テンプレートを読み込んでいます。</p>
  {:else if !templates.length}
    <p class="panel empty">
      保存したテンプレートはありません。待合室や対局結果で部屋の設定を保存できます。
    </p>
  {:else}
    <div class="stack">
      {#if templates.length > 4 || templateSearch}
        <input
          type="search"
          aria-label="テンプレートを絞り込み"
          placeholder="名前・ルール・botで検索"
          bind:value={templateSearch}
        />
      {/if}
      {#each matchingTemplates as t (t.id)}
        <div class="spread">
          <div>
            <div class="row">
              <b>{t.name}</b>
              <button
                class="link preview"
                aria-label={(t.eventBundle?.preset.name ?? presetLabel(t.config.settings)) +
                  ' ・ ' +
                  t.name +
                  'のテンプレートを確認'}
                onclick={() => inspectTemplate(t)}
              >
                {t.eventBundle?.preset.name ?? presetLabel(t.config.settings)}
              </button>
            </div>
            <small class="muted">
              {t.config.title ? t.config.title + ' ・ ' : ''}{clockLabel(t.config.clock)} ・ bot {t
                .bots.length}人 ・ {accessLabels[t.config.access]}{t.config.ranked
                ? ' ・ レート戦'
                : ''}{t.config.settings.openHands
                ? ' ・ ' + openHandsLabel
                : t.config.spectatorHands
                  ? ' ・ 観戦者に手札を公開'
                  : ''}
            </small>
          </div>
          <div class="row">
            {#if quickTemplate(t)}
              <button disabled={busy || !$online} onclick={() => run(() => startTemplate(t))}>
                botとすぐ対局
              </button>
            {/if}
            <button
              disabled={busy || !$online}
              onclick={() => run(() => create({ template: t.id }))}
            >
              この設定で作る
            </button><button disabled={busy || !$online} onclick={() => run(() => remove(t))}>
              削除
            </button>
          </div>
        </div>
      {:else}
        <p class="muted">一致するテンプレートがありません。</p>
      {/each}
    </div>
  {/if}
</div>

<style>
  button.preview {
    text-align: start;
    line-height: 1.7;
  }
</style>

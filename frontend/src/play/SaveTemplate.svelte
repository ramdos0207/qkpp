<script lang="ts">
  import { onDestroy } from 'svelte'
  import { call, me, toast } from '../app'
  import { accessLabels, clockLabel, levels, type Room, type Send, type Template } from './api'

  export let room: Room
  export let busy: boolean
  export let send: Send
  export let afterSave: (() => void) | undefined = undefined
  export let fromResult = false

  const account = $me.id
  let mounted = true
  let saving = false
  let saved = ''
  let title = fromResult ? suggestion(room) : ''
  $: bots = room.players.filter((p) => p.level > 0)
  onDestroy(() => {
    mounted = false
  })

  function suggestion(source: Room) {
    const setting = source.config.settings
    const machines = source.players.filter((p) => p.level > 0)
    const level =
      machines.length === 1
        ? machines[0].botKind === 'published'
          ? machines[0].name
          : levels[machines[0].level] + 'bot'
        : machines.length
          ? 'bot' + machines.length + '人'
          : ''
    const name = [
      source.label,
      source.config.capacity ? '定員' + source.config.capacity + '人' : '',
      level,
    ]
      .filter(Boolean)
      .join('・')
    return Array.from(name).slice(0, 32).join('')
  }
  async function save() {
    const name = title.trim()
    if (!name || busy || saving) return
    saving = true
    const revision = room.setupRevision
    try {
      const templates = await call<Template[]>('play.templates')
      if (!mounted || $me.id !== account) return
      if (revision !== room.setupRevision || busy) {
        toast('部屋が更新されました。設定を確認してもう一度保存してください。', true)
        return
      }
      if (
        templates.some((t) => t.name === name) &&
        !confirm('同じ名前の「' + name + '」があります。現在の設定で上書きしますか？')
      )
        return
      if (!(await send('saveTemplate', { name })) || !mounted) return
      saved = name
      title = ''
      afterSave?.()
      toast('部屋テンプレートから同じ設定で部屋を作れます。')
    } catch (e) {
      if (mounted) toast((e as Error).message, true)
    } finally {
      saving = false
    }
  }
</script>

<div class="save">
  {#if fromResult}
    <small>
      {room.label} ・ {accessLabels[room.config.access]} ・ {clockLabel(room.config.clock)} ・ {room
        .config.ranked
        ? 'レート戦'
        : 'レートなし'} ・ bot {bots.length}人
      {#if room.config.spectatorHands}
        ・ 観戦者に手札を公開{/if}
    </small>
    {#if room.config.title}<small>部屋名　{room.config.title}</small>{/if}
  {/if}
  <small class="muted">
    部屋名・ルール・時計・公開範囲・観戦者への手札公開・定員・レートの設定・先手の席・botを自分用に保存します。ほかの人は招待されません。
  </small>
  <form class="row" on:submit|preventDefault={save}>
    <input
      aria-label="テンプレート名"
      placeholder="テンプレート名"
      bind:value={title}
      disabled={saving}
      maxlength="32"
      required
    />
    <button disabled={busy || saving || !title.trim()}>保存</button>
  </form>
  {#if saved}
    <small role="status">
      「{saved}」を保存しました。<a href="#/play/templates">部屋テンプレートを見る</a>
    </small>
  {/if}
</div>

<style>
  .save {
    display: grid;
    gap: 8px;
    margin-top: 12px;
  }
  form.row {
    flex-wrap: nowrap;
  }
  input {
    min-width: 0;
    flex: 1;
  }
</style>

<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { ChevronLeft, ChevronRight, Download, Share2, X } from '@lucide/svelte'
  import type { Active } from './api'
  import { displayName, highlights } from './highlights'
  import { renderImage } from './download'

  interface Props {
    room: Active
    anonymous: boolean
    close: () => void
  }

  let { room, anonymous = $bindable(), close }: Props = $props()

  let dialog = $state<HTMLDialogElement>()!
  const initial = untrack(() => highlights(room).find((item) => !item.move.penalty)?.index ?? -1)
  const moves = $derived(
    room.view.log.flatMap((m, index) => {
      if (index < (room.practiceFrom || 0) || m.penalty || m.action.type !== 'play') return []
      const line = m.text.length > 36 ? m.text.slice(0, 35) + '…' : m.text
      return [{ index, seat: m.seat, line }]
    }),
  )
  const authors = $derived(new Set(moves.map((m) => m.seat)))
  let seat = $state(-1)
  let selected = $state(initial)
  let generation = 0
  let preview = $state<string>()
  let file = $state<File>()
  let shareable = $state(false)
  let error = $state('')

  onMount(() => {
    dialog.showModal()
    return () => {
      generation++
      release()
    }
  })

  function byPlayer(id: number) {
    seat = id
    if (id !== -1 && room.view.log[selected]?.seat !== id)
      selected = moves.find((m) => m.seat === id)?.index ?? -1
  }
  function release() {
    if (preview) URL.revokeObjectURL(preview)
    preview = undefined
    file = undefined
    shareable = false
  }
  async function render(index: number, mask: boolean) {
    const request = ++generation
    // Immediately remove an unmasked preview while redrawing it anonymously.
    untrack(release)
    error = ''
    try {
      const next = await renderImage(room, mask, index === initial ? undefined : index)
      if (request !== generation) return
      preview = URL.createObjectURL(next)
      file = next
      try {
        shareable = !!navigator.canShare?.({ files: [next] })
      } catch {
        shareable = false
      }
    } catch {
      if (request === generation)
        error = '画像を作れませんでした。別の手を選ぶか、開き直してください。'
    }
  }
  async function share() {
    if (!file || !shareable) return
    const current = file
    try {
      await navigator.share({ files: [current] })
    } catch (e) {
      if ((e as Error).name !== 'AbortError' && file === current)
        error = '共有できませんでした。画像を保存してお使いください。'
    }
  }
  const list = $derived(seat === -1 ? moves : moves.filter((m) => m.seat === seat))
  const place = $derived(list.findIndex((m) => m.index === selected))
  $effect(() => {
    void render(selected, anonymous)
  })
</script>

<dialog closedby="any" bind:this={dialog} onclose={close} aria-label="結果画像を編集">
  <div class="stack">
    <div class="spread">
      <h2>結果画像を編集</h2>
      <button class="icon" aria-label="閉じる" onclick={() => dialog.close()}>
        <X size={20} />
      </button>
    </div>
    <div class="preview">
      {#if preview}
        <img alt="結果画像のプレビュー" src={preview} />
      {:else if !error}
        <small role="status">画像を作っています。</small>
      {/if}
    </div>
    {#if moves.length}
      <div class="fields">
        {#if authors.size > 1}
          <label class="field">
            札を出した人
            <select value={seat} onchange={(e) => byPlayer(Number(e.currentTarget.value))}>
              <option value={-1}>全員</option>
              {#each room.players as player, i}
                {#if authors.has(i)}
                  <option value={i}>
                    {displayName(player, i, anonymous)}{room.me === i ? '（自分）' : ''}
                  </option>
                {/if}
              {/each}
            </select>
          </label>
        {/if}
        <div class="steps">
          <button
            class="icon"
            disabled={place <= 0}
            aria-label="前の手を載せる"
            onclick={() => (selected = list[place - 1].index)}
          >
            <ChevronLeft size={20} />
          </button>
          <label class="field">
            画像に載せる手
            <select bind:value={selected}>
              <option value={-1}>順位だけ</option>
              {#each list as move}
                <option value={move.index}>
                  {move.index + 1}手目　{move.line}{seat === -1 && authors.size > 1
                    ? '　' + displayName(room.players[move.seat], move.seat, anonymous)
                    : ''}
                </option>
              {/each}
            </select>
          </label>
          <button
            class="icon"
            disabled={place + 1 >= list.length}
            aria-label="次の手を載せる"
            onclick={() => (selected = list[place + 1].index)}
          >
            <ChevronRight size={20} />
          </button>
        </div>
      </div>
    {/if}
    <label class="check"><input type="checkbox" bind:checked={anonymous} />名前を伏せる</label>
    {#if !anonymous && room.config.access !== 'public'}
      <small class="warning">
        公開されていない卓です。参加者の名前を共有してよいか確認してください。
      </small>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="spread">
      <small class="muted num">PNG　1200 × 630</small>
      <div class="row">
        {#if shareable}<button onclick={share}><Share2 size={16} />画像を共有</button>{/if}
        {#if preview && file}
          <a class="button primary" href={preview} download={file.name}>
            <Download size={16} />この画像を保存
          </a>
        {/if}
      </div>
    </div>
  </div>
</dialog>

<style>
  dialog {
    width: 760px;
  }
  .stack {
    gap: 16px;
  }
  .preview {
    aspect-ratio: 1200 / 630;
    background: var(--surface);
    display: grid;
    place-items: center;
    border: 2px solid var(--line);
    border-radius: var(--radius);
    overflow: hidden;
  }
  img {
    display: block;
    width: 100%;
    height: auto;
  }
  .fields {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
  }
  .fields > label {
    flex: 1 1 168px;
  }
  .steps {
    flex: 2 1 280px;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: end;
    gap: 8px;
    min-width: 0;
  }
  label,
  select {
    min-width: 0;
    width: 100%;
  }
</style>

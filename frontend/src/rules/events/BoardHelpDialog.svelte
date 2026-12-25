<script lang="ts">
  import { prefs } from '../../app'
  import type { EventView, Field } from './types'

  interface Props {
    view: EventView
    hasEquation: boolean
    fields: Field[]
  }

  let { view, hasEquation, fields }: Props = $props()

  let dialog = $state<HTMLDialogElement>()!

  export function open() {
    dialog?.showModal()
  }
</script>

<dialog closedby="any" bind:this={dialog} aria-label="手札の操作">
  <h2>手札の操作</h2>
  <p>
    札を選ぶと順番が付きます。もう一度選ぶと外れます。複数の入力欄があるときは先に欄を選んでください。
  </p>
  {#if hasEquation && fields.some((f) => f.name === 'factors')}
    <p>
      合成数を出すときは「因数を追加」を押し、底を手札から選びます。指数を重ねるには、札を選ぶたびに右上の「指数」を押します。指数は省略できます。
    </p>
    {#if $prefs.keys}<p>= で分解を始め、* で次の因数、^ で指数に移ります。</p>{/if}
  {/if}
  {#if $prefs.keys}
    {#if hasEquation}
      <p>Xを選び、Vの後に0〜9・A・T・J・Q・Kを押すと値を指定できます。Escで宣言を取り消します。</p>
    {/if}
    <p>
      数字・A T J Q K X で選択。1 は A、0 は T です。Backspace で末尾を外し、Esc で選び直せます。
      Ctrl+Z で戻し、Ctrl+Shift+Z で進めます。
    </p>
    <p>Bで手を3つまで控え、Shift+Bで順に戻せます。札が手元に残っていれば次の手番にも使えます。</p>
    <p>
      {$prefs.playKey} で確定。{#if view.actions.some((a) => a.id === 'draw')}{$prefs.drawKey}
        でドロー。{/if}{#if view.actions.some((a) => a.id === 'pass')}{$prefs.passKey} でパス。{/if}
    </p>
  {/if}
  <button onclick={() => dialog.close()}>閉じる</button>
</dialog>

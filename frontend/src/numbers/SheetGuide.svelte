<script lang="ts">
  import SheetReview from './SheetReview.svelte'
  import { selectionAt } from './sheet-navigation'
  const names = ['先手', '後手']
  const sample = [
    '先手:(4)',
    '後手:(A)',
    '先手:D(2)24,P(3)',
    '後手:%',
    '先手:43',
    '後手:%',
    '先手:2#',
  ].join('\n')
  let visible = !!selectionAt('/math/records', sample, names)
</script>

<details bind:open={visible}>
  <summary>数譜の書き方と検討例</summary>
  {#if visible}
    <div class="stack examples">
      <p>1行に「名前:内容」を1手ずつ書きます。1はA、10〜13はT・J・Q・K、ジョーカーはXです。</p>
      <table>
        <tbody>
          <tr><td>配札</td><td class="number">先手:(QKA72)</td></tr>
          <tr><td>席だけ記録</td><td class="number">後手:()</td></tr>
          <tr><td>引いて出す</td><td class="number">先手:D(5)257</td></tr>
          <tr><td>誤宣言で引く</td><td class="number">後手:9T7,P(422)</td></tr>
          <tr><td>XをQにする</td><td class="number">先手:XK|X=Q</td></tr>
          <tr><td>合成数出し</td><td class="number">後手:6=2*3</td></tr>
          <tr><td>指数を使う</td><td class="number">先手:32=2^5</td></tr>
          <tr><td>パス</td><td class="number">後手:%</td></tr>
          <tr><td>上がり</td><td class="number">先手:QK#</td></tr>
        </tbody>
      </table>
      <h3>検討例　誤宣言の後を読む</h3>
      <p>
        先手は2を引いて24と宣言し、ペナルティで3を引きます。手元に残った4・2・3をどう出すか、手順を再現して試せます。
      </p>
      <div class="number sample">{sample}</div>
      <SheetReview
        text={sample}
        {names}
        title="検討例"
        label="例の手順を振り返る"
        path="/math/records"
      />
    </div>
  {/if}
</details>

<style>
  .examples {
    padding-top: 12px;
    gap: 12px;
  }
  .sample {
    white-space: pre-wrap;
    padding: 12px;
    background: var(--bg);
    border-radius: var(--radius);
  }
  td {
    padding: 4px;
  }
</style>

<script lang="ts">
  import { route } from '../app'
  import Lookup from './Lookup.svelte'
</script>

<div class="page">
  <h1>素数判定</h1>
  <nav class="tabs" aria-label="素数判定">
    <a class:active={!$route[1]} href="#/math">調べる</a>
    <a class:active={$route[1] === 'live'} href="#/math/live">対局支援</a>
    <a class:active={$route[1] === 'import'} href="#/math/import">取り込む</a>
  </nav>
  <Lookup />
</div>

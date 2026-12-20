<script lang="ts">
  import { onMount } from 'svelte'
  import { me, traqAuthUrl, traqEnabled } from './app'

  onMount(() => {
    if (!$me.guest) return location.replace('#/')
    if (!$traqEnabled) return location.replace('#/user/login')

    let active = true
    traqAuthUrl('login')
      .then((url) => {
        if (active) location.replace(url)
      })
      .catch(() => {
        if (active) location.replace('#/user/login/traq-error')
      })
    return () => {
      active = false
    }
  })
</script>

<p class="empty" role="status">traQのログイン画面に移動しています。</p>

<script lang="ts">
  interface Props {
    user: { name: string; icon?: string; iconUrl?: string }
    size?: number
  }

  let { user, size = 36 }: Props = $props()
  let failed = $state<string>()
  const letter = $derived(user.icon || [...user.name][0]?.toUpperCase() || 'Q')
</script>

<span
  class="avatar"
  aria-hidden="true"
  style:width={size + 'px'}
  style:font-size={size > 48 ? 'var(--xl)' : size > 32 ? 'var(--md)' : 'var(--sm)'}
>
  {#if user.iconUrl && user.iconUrl !== failed}
    <img
      src={user.iconUrl}
      width={size}
      height={size}
      alt=""
      onerror={(event) => (failed = event.currentTarget.getAttribute('src') || '')}
    />
  {:else}
    {letter}
  {/if}
</span>

<style>
  .avatar {
    aspect-ratio: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    border-radius: 50%;
    color: var(--accent);
    background: var(--subtle);
    font-weight: 700;
    line-height: 1;
    overflow: hidden;
    letter-spacing: 0;
  }
</style>

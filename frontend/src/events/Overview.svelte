<script lang="ts">
  import { dateText } from '../app'
  import { presets } from '../rules/types'
  import { modes, status, type EventInfo } from './model'
  interface Props {
    event: EventInfo
  }

  let { event }: Props = $props()
</script>

<div class="info">
  <div class="row">
    <span class="tag" class:accent={event.status === 'open' || event.status === 'playing'}>
      {status[event.status]}
    </span>
    <small class="muted">{dateText(event.start)}</small>
    {#if event.club}<a href={'#/clubs/' + event.club}>クラブ限定</a>{/if}
  </div>
  <h2><a href={'#/events/' + event.id}>{event.name}</a></h2>
  <div class="row notes">
    <strong>
      {event.teamSize === 1 ? '個人戦' : 'クラブ団体戦（' + event.teamSize + '人制）'}
    </strong>
    <span>{event.onsite ? '対面' + (event.venue ? ' ・ ' + event.venue : '') : 'オンライン'}</span>
    <span>{modes[event.mode]}</span><span>{event.customName ?? presets[event.preset]}</span><span>
      {event.target}本先取
    </span>
    {#if event.spectatorHands}<span class="tag">観戦者に手札を公開</span>{/if}
    <span>主催　{[event.owner, ...event.hosts].map((h) => h.name).join('、')}</span>
  </div>
</div>

<style>
  .info {
    display: grid;
    gap: 8px;
  }
  .notes {
    color: var(--muted);
    font-size: var(--sm);
    gap: 4px 16px;
  }
  strong {
    color: var(--text);
  }
  h2 a {
    color: inherit;
    text-decoration: none;
  }
  h2 a:hover {
    color: var(--accent);
  }
</style>

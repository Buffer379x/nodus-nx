<script lang="ts">
  let { name, css = '' }: { name: string; css?: string } = $props();
</script>
<svg class="k {css}" viewBox="0 0 10 10" aria-hidden="true">
  {#if name === 'online'}<circle cx="5" cy="5" r="3.6" fill="currentColor" />
  {:else if name === 'offline'}<circle cx="5" cy="5" r="3.1" fill="none" stroke="currentColor" stroke-width="1.5" />
  {:else if name === 'stopped'}<path d="M1.8 1.8h6.4v6.4H1.8z" fill="currentColor" />
  {:else if name === 'yes'}<path d="M1.5 5.2 4 7.7l4.5-5.2" fill="none" stroke="currentColor" stroke-width="1.6" />
  {:else if name === 'warn'}<path d="M5 .6 9.7 9.2H.3z" fill="currentColor" />
  {:else if name === 'err'}<path d="M5 0l5 5-5 5-5-5z" fill="currentColor" />
  {:else if name === 'documented'}<path d="M2 1.5h6v7H2z" fill="none" stroke="currentColor" stroke-width="1.4" />
  {:else}<circle cx="5" cy="5" r="3.4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-dasharray="1.7 1.86" />{/if}
</svg>

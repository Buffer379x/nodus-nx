<script lang="ts">
  let { on, label, change, disabled = false }: { on: boolean; label: string; change: (v: boolean) => void; disabled?: boolean } = $props();
</script>
<button class="swi" role="switch" aria-checked={on} aria-label={label} {disabled} onclick={() => change(!on)}><span>{on ? 'an' : 'aus'}</span><i></i></button>

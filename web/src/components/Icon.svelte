<script module lang="ts">
  const files = import.meta.glob<string>('../assets/icons/*.svg', { eager: true, query: '?raw', import: 'default' });
  const BODY: Record<string, string> = {};
  for (const [p, s] of Object.entries(files)) BODY[p.split('/').pop()!.slice(0, -4)] = s.replace(/<!--[\s\S]*?-->/g, '').replace(/^[\s\S]*?<svg[^>]*>/, '').replace(/<\/svg>[\s\S]*$/, '').trim();
</script>
<script lang="ts">
  let { name }: { name: string } = $props();
</script>
<!-- Inhalt stammt aus dem Build, nie aus Daten. -->
<svg class="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{@html BODY[name] ?? ''}</svg>

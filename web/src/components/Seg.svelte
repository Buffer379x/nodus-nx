<script lang="ts">
  let { value, options, label, change }: { value: string; options: [string, string][]; label: string; change: (v: string) => void } = $props();
</script>
<div class="seg" role="group" aria-label={label}>{#each options as [v, t]}<button aria-pressed={value === v} onclick={() => change(v)}>{t}</button>{/each}</div>

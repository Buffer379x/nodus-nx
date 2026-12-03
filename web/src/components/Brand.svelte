<script lang="ts">
  import { MARK, WORD } from '../brand';
  let { word = true }: { word?: boolean } = $props();
</script>
<!-- Beides stammt aus dem Build. -->
<span class="mark" aria-hidden="true">{@html MARK}</span>{#if word}<span class="word" aria-hidden="true">{@html WORD}</span>{/if}

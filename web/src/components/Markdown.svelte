<script lang="ts">
  import { blocks, plain, type Block, type Inline } from '../lib/md';
  let { src, check }: { src: string; check?: (line: number) => void } = $props();
  const tree = $derived(blocks(src));
</script>

{#snippet line(l: Inline[])}{#each l as x}{#if x.t === 'text'}{x.v}{:else if x.t === 'code'}<code>{x.v}</code>{:else if x.t === 'br'}<br />{:else if x.t === 'a'}<a class="lnk" href={x.href} target={x.out ? '_blank' : undefined} rel={x.out ? 'noopener noreferrer' : undefined}>{@render line(x.kids)}</a>{:else if x.t === 'b'}<strong>{@render line(x.kids ?? [])}</strong>{:else if x.t === 'i'}<em>{@render line(x.kids ?? [])}</em>{:else}<s>{@render line(x.kids ?? [])}</s>{/if}{/each}{/snippet}
{#snippet list(l: Block[])}
  {#each l as b}
    {#if b.t === 'h'}<svelte:element this={'h' + Math.min(6, b.n + 1)} id="p-{b.id}">{@render line(b.kids)}</svelte:element>
    {:else if b.t === 'p'}<p>{@render line(b.kids)}</p>
    {:else if b.t === 'code'}<pre><code>{b.v}</code></pre>
    {:else if b.t === 'hr'}<hr />
    {:else if b.t === 'quote'}<blockquote>{@render list(b.kids)}</blockquote>
    {:else if b.t === 'table'}<div class="ox"><table><thead><tr>{#each b.head as h, i}<th class={b.align[i]}>{@render line(h)}</th>{/each}</tr></thead><tbody>{#each b.rows as r}<tr>{#each r as c, i}<td class={b.align[i]}>{@render line(c)}</td>{/each}</tr>{/each}</tbody></table></div>
    {:else}
      {#snippet items()}{#each b.items as x}<li class:todo={x.done !== undefined}>{#if x.done !== undefined}<input type="checkbox" class="cbx" checked={x.done} disabled={!check} aria-label={plain(x.kids)} onchange={() => check?.(x.line)} />{/if}<span>{@render line(x.kids)}</span>{#if x.sub}{@render list(x.sub)}{/if}</li>{/each}{/snippet}
      {#if b.ordered}<ol start={b.start}>{@render items()}</ol>{:else}<ul>{@render items()}</ul>{/if}
    {/if}
  {/each}
{/snippet}

<div class="md">{@render list(tree)}</div>

<script lang="ts">
  import { app, resource } from '../lib/app.svelte';
  import { post } from '../lib/api';
  import { when } from '../lib/format';
  import { row } from '../lib/rows.svelte';
  import type { PageInfo } from '../lib/types';
  import Icon from '../components/Icon.svelte';
  import Page from '../components/Page.svelte';
  const r = resource<PageInfo[]>(() => '/pages');
  const add = () => (app.form = { title: 'Neue Seite', fields: [{ key: 'title', label: 'Titel', required: true, value: '' }], ok: 'Anlegen', submit: async (v) => { const p = await post<{ id: number }>('/pages', { title: v.title, body: '' }); app.go(`seiten/${p.id}?bearbeiten=1`); } });
</script>

{#snippet acts()}<button class="btn" onclick={add}><Icon name="plus" /><span class="w-m">Seite</span></button>{/snippet}
<Page title="Seiten" icon="note" crumbs={[['Module']]} {acts}>
  <div class="scroll">
    {#if !r.data}<p class="load">{r.error?.message ?? 'Wird geladen …'}</p>
    {:else if !r.data.length}<div class="pad"><div class="empty"><p><b>Noch gibt es keine Seite.</b> Hier stehen Anleitungen und Notizen, in Markdown geschrieben und mit Geräten verknüpft.</p><div class="acts2"><button class="btn pri" onclick={add}><Icon name="plus" />Seite anlegen</button></div></div></div>
    {:else}<div class="mpad"><section class="sec"><table aria-label="Seiten"><colgroup><col style:width="34ch" /><col class="w-m" /><col style:width="14ch" /></colgroup><thead><tr><th>Seite</th><th class="w-m">Verknüpft mit</th><th class="n">geändert</th></tr></thead>
      <tbody>{#each r.data as p (p.id)}<tr data-row="p-{p.id}" data-href="seiten/{p.id}" use:row><td><a href="#/seiten/{p.id}" tabindex="-1">{p.title}</a></td><td class="tx2 w-m">{p.entities.map((e) => e.name).join(', ')}</td><td class="n mut">{when(p.updated_at)}</td></tr>{/each}</tbody></table></section></div>{/if}
  </div>
</Page>

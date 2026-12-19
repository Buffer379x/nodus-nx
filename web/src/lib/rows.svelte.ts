/** Tastaturauswahl von Zeilen. Ohne eigene Steuerung gelten die Zeilen mit data-row im Arbeitsbereich. */
export interface RowControl { move: (d: number | 'first' | 'last') => void; open: () => void; ip: () => string | null; toggle?: () => void; }

class Rows {
  control: RowControl | null = null;
  list() { return [...document.querySelectorAll<HTMLElement>('#main [data-row]')].filter((r) => r.getClientRects().length); }
  current() { return document.querySelector<HTMLElement>('#main [data-row].sel'); }
  select(r: HTMLElement | undefined | null, scroll = true) {
    if (!r) return;
    const o = this.current();
    if (o && o !== r) { o.classList.remove('sel'); o.tabIndex = -1; }
    r.classList.add('sel');
    r.tabIndex = 0;
    r.focus({ preventScroll: true });
    if (scroll) r.scrollIntoView({ block: 'nearest' });
  }
  move(d: number | 'first' | 'last') {
    if (this.control) return this.control.move(d);
    const l = this.list(), c = this.current(), i = c ? l.indexOf(c) : -1;
    if (!l.length) return;
    const n = d === 'first' ? 0 : d === 'last' ? l.length - 1 : i < 0 ? (d > 0 ? 0 : l.length - 1) : Math.max(0, Math.min(l.length - 1, i + d));
    this.select(l[n]);
  }
  open() {
    if (this.control) return this.control.open();
    const cur = this.current();
    if (!cur) return;
    if (cur.dataset.href) location.hash = '#/' + cur.dataset.href;
    else cur.click();
  }
  ip() { return this.control ? this.control.ip() : (this.current()?.dataset.ip ?? document.querySelector<HTMLElement>('#main [data-main-ip]')?.dataset.mainIp ?? null); }
}
export const rows = new Rows();

/** Aktion für anklickbare Zeilen: Klick wählt, auf schmalen Fenstern öffnet er. Doppelklick öffnet. */
export function row(node: HTMLElement, opt: { open?: 'click' } = {}) {
  node.tabIndex = -1;
  const inner = (e: Event) => (e.target as HTMLElement).closest('a,button,input,select,textarea,label');
  const click = (e: MouseEvent) => {
    if (inner(e)) return;
    rows.select(node, false);
    if (node.dataset.href && (opt.open === 'click' || matchMedia('(max-width: 900px)').matches)) location.hash = '#/' + node.dataset.href;
  };
  const dbl = (e: MouseEvent) => { if (!inner(e) && node.dataset.href) location.hash = '#/' + node.dataset.href; };
  node.addEventListener('click', click);
  node.addEventListener('dblclick', dbl);
  return { destroy() { node.removeEventListener('click', click); node.removeEventListener('dblclick', dbl); } };
}

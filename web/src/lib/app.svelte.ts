import { schemeOf, themeOf } from '../themes';
import { ApiError, get, post, put, setToken, whenLoggedOut } from './api';
import type { Boot, Meta, Tree } from './types';

const ls = {
  get: (k: string) => { try { return localStorage.getItem('nodus-' + k); } catch { return null; } },
  set: (k: string, v: string) => { try { localStorage.setItem('nodus-' + k, v); } catch { /* ohne Speicher */ } },
};
export type Mode = 'dark' | 'light' | 'system';
export interface FormField {
  key: string; label: string; type?: 'text' | 'password' | 'number' | 'select' | 'textarea' | 'check' | 'date' | 'note' | 'color'; value?: string | boolean; options?: [value: string, text: string][]; list?: string[]; hint?: string; required?: boolean; placeholder?: string; disabled?: boolean; full?: boolean;
}
export interface FormSpec { title: string; text?: string; fields: FormField[]; ok: string; danger?: boolean; submit: (v: Record<string, any>) => Promise<unknown> }
export interface EntitySpec { id?: number; kind?: string; preset?: { ip?: string; host?: number; kind?: string } }
export type DetailTarget =
  | { kind: 'entity'; id: number; ip?: string; networkId?: number }
  | { kind: 'ip'; ip: string; networkId?: number; cell?: string; rangeLabel?: string; rangeType?: string };

const root = document.documentElement;
export const narrow = () => matchMedia('(max-width: 900px)').matches;

class App {
  boot = $state<Boot | null>(null);
  bootError = $state('');
  meta = $state.raw<Meta | null>(null);
  tree = $state.raw<Tree | null>(null);
  /** Zähler, der nach jeder Änderung am Bestand steigt. Ansichten laden dann neu. */
  revision = $state(0);
  live = $state(false);
  route = $state({ path: 'dashboard', parts: ['dashboard'], query: new URLSearchParams() });
  mode = $state<Mode>((ls.get('mode') as Mode) || 'dark');
  theme = $state(themeOf(root.dataset.theme));
  scheme = $state(schemeOf(root.dataset.scheme));
  row = $state(root.dataset.row || '24');
  mapPos = $state<'left' | 'right'>((ls.get('map-pos') as 'left' | 'right') || 'left');
  mapOpen = $state<boolean>(ls.get('map-open') !== '0');
  detailOpen = $state(false);
  detail = $state.raw<DetailTarget | null>(null);
  #mapPrefSet = false;
  nav = $state(ls.get('nav') !== '0');
  insp = $state(innerWidth > 1240 && ls.get('insp') !== '0');
  /** Verlauf am rechten Rand. Aus, bis er gebraucht wird. */
  hist = $state(innerWidth > 1240 && ls.get('hist') === '1');
  drawer = $state(false);
  message = $state<{ text: string; tone: '' | 'warn'; undo?: () => void } | null>(null);
  layer = $state<'' | 'palette' | 'keys'>('');
  form = $state.raw<FormSpec | null>(null);
  entityForm = $state.raw<EntitySpec | null>(null);
  /** Anfangswert der Palette. */
  query = $state('');
  recent: { path: string; title: string; icon: string }[] = [];
  #timer = 0;
  #busy = false;
  #again = false;
  #events: EventSource | null = null;
  #media = matchMedia('(prefers-color-scheme: light)');

  constructor() {
    this.#media.addEventListener('change', () => this.paint());
    addEventListener('hashchange', () => this.readRoute());
    whenLoggedOut(() => this.start());
  }

  get settings(): Record<string, any> { return this.meta?.settings ?? {}; }
  get dark() { return root.dataset.mode !== 'light'; }

  async start() {
    this.#events?.close();
    this.meta = null;
    this.tree = null;
    try {
      const b = await get<Boot>('/boot');
      setToken(b.token);
      this.bootError = '';
      this.look(b.appearance ?? {});
      this.boot = b;
      if (b.user) await this.enter();
    } catch (e) {
      this.bootError = (e as Error).message;
    }
  }
  async enter() {
    await this.refresh();
    this.#listen();
    const start = this.settings.general?.start;
    if (!location.hash) location.replace('#/' + (start && !['uebersicht', 'inventar', 'netze'].includes(start) ? start : 'dashboard'));
    this.readRoute();
  }
  signedIn(user: string, token: string) {
    setToken(token);
    if (this.boot) this.boot = { ...this.boot, user, token, setup: false };
    return this.enter();
  }
  async logout() {
    await post('/logout').catch(() => {});
    await this.start();
  }
  #listen() {
    this.#events?.close();
    const es = (this.#events = new EventSource('/api/v1/events'));
    es.onopen = () => (this.live = true);
    es.addEventListener('revision', (e) => { if (+(e as MessageEvent).data !== this.meta?.revision) this.refresh(); });
    es.onerror = () => {
      this.live = false;
      // Der Browser verbindet neu. Nur bei endgültigem Ende (abgemeldet) prüfen wir selbst.
      if (es.readyState === EventSource.CLOSED) setTimeout(() => es === this.#events && this.start(), 3000);
    };
  }
  /** Zusammengefasst: Während eines Abrufs eintreffende Änderungen lösen genau einen weiteren aus. */
  async refresh() {
    if (this.#busy) { this.#again = true; return; }
    this.#busy = true;
    try {
      const [meta, tree] = await Promise.all([get<Meta>('/meta'), get<Tree>('/tree')]);
      this.meta = meta;
      this.tree = tree;
      this.look(meta.settings.appearance ?? {});
      this.revision++;
    } catch (e) {
      if (!(e instanceof ApiError && e.code === 'login')) this.say((e as Error).message, 'warn');
    }
    setTimeout(() => {
      this.#busy = false;
      if (this.#again) { this.#again = false; this.refresh(); }
    }, 250);
  }

  readRoute() {
    const [path, q] = location.hash.replace(/^#\/?/, '').split('?');
    let clean = decodeURIComponent(path || 'dashboard').replace(/\/$/, '');
    const parts = clean.split('/');
    // Entfernte Ansichten leiten sauber weiter; einzelne Geräte öffnen das Slide-In-Fenster.
    if (parts[0] === 'geraet' && parts[1] && !parts[2] && /^\d+$/.test(parts[1])) {
      this.openEntity(+parts[1]);
      if (this.route.path !== clean) {
        history.replaceState(null, '', '#/' + (this.route.path || 'dashboard'));
        return;
      }
      clean = 'dashboard';
    } else if (['uebersicht', 'inventar', 'netze'].includes(parts[0])) {
      clean = 'dashboard';
      history.replaceState(null, '', '#/dashboard' + (q ? '?' + q : ''));
    }
    this.route = { path: clean, parts: clean.split('/'), query: new URLSearchParams(q ?? '') };
    this.drawer = false;
    if (narrow()) this.hist = false;
  }
  openEntity(id: number, ctx?: { ip?: string; networkId?: number }) {
    this.detail = { kind: 'entity', id, ...ctx };
    this.detailOpen = true;
  }
  openIp(ip: string, ctx?: { networkId?: number; cell?: string; rangeLabel?: string; rangeType?: string }) {
    this.detail = { kind: 'ip', ip, ...ctx };
    this.detailOpen = true;
  }
  setDetail(t: DetailTarget | null) {
    this.detail = t;
  }
  toggleDetail() {
    this.detailOpen = !this.detailOpen;
  }
  closeDetail() {
    this.detailOpen = false;
  }
  go(path: string) {
    const h = '#/' + path;
    if (location.hash === h) this.readRoute();
    else location.hash = h;
  }
  /** Merkt die zuletzt besuchten Seiten für die Palette. */
  visit(title: string, icon: string) {
    this.recent = [{ path: this.route.path, title, icon }, ...this.recent.filter((r) => r.path !== this.route.path)].slice(0, 8);
  }

  /** Erscheinungsbild vom Server übernehmen. */
  look(a: Record<string, any>, applyMapOpen = false) {
    this.theme = themeOf(a.theme);
    this.scheme = schemeOf(a.scheme);
    this.row = a.row ?? '24';
    if (a.map_pos === 'left' || a.map_pos === 'right') this.mapPos = a.map_pos;
    if ((applyMapOpen || !this.#mapPrefSet) && typeof a.map_open === 'boolean') {
      this.mapOpen = a.map_open;
      this.#mapPrefSet = true;
    }
    this.paint();
  }
  paint() {
    const m = this.mode === 'system' ? (this.#media.matches ? 'light' : 'dark') : this.mode;
    Object.assign(root.dataset, { theme: this.theme.id, scheme: this.scheme.id, row: this.row, mode: m });
    ls.set('theme', this.theme.id); ls.set('scheme', this.scheme.id); ls.set('row', this.row); ls.set('mode', this.mode);
    ls.set('map-pos', this.mapPos); ls.set('map-open', this.mapOpen ? '1' : '0');
  }
  toggleMap() {
    this.mapOpen = !this.mapOpen;
    this.#mapPrefSet = true;
    ls.set('map-open', this.mapOpen ? '1' : '0');
  }
  setMode(m: Mode) { this.mode = m; this.paint(); }
  async setAppearance(p: Record<string, any>) {
    const next = { theme: this.theme.id, scheme: this.scheme.id, row: this.row, ...(this.settings.appearance ?? {}), ...p };
    this.look(next, 'map_open' in p);
    await this.save('appearance', next);
  }
  async save(key: string, value: Record<string, any>) {
    if (this.meta) this.meta = { ...this.meta, settings: { ...this.meta.settings, [key]: value } };
    await this.run(() => put('/settings/' + key, value));
  }
  /** Verschiebt eine gespeicherte Ansicht an den Platz einer anderen. */
  async moveView(id: number, to: number) {
    const l = this.meta!.views.map((v) => v.id), i = l.indexOf(id);
    if (i < 0 || to < 0 || to >= l.length || to === i) return;
    l.splice(to, 0, ...l.splice(i, 1));
    const by = <T extends { id: number }>(x: T[]) => [...x].sort((a, b) => l.indexOf(a.id) - l.indexOf(b.id));
    this.meta = { ...this.meta!, views: by(this.meta!.views) };
    this.tree = { ...this.tree!, views: by(this.tree!.views) };
    await this.run(() => put('/views/order', l));
  }
  setNav(on: boolean) { if (narrow()) this.drawer = on; else { this.nav = on; ls.set('nav', on ? '1' : '0'); } }
  toggleNav() { this.setNav(!(narrow() ? this.drawer : this.nav)); }
  /** Inspektor und Verlauf teilen sich den rechten Rand. */
  toggleInsp() { const on = this.hist || !this.insp; if (this.hist) this.toggleHist(); this.insp = on; ls.set('insp', on ? '1' : '0'); }
  toggleHist() { this.hist = !this.hist; ls.set('hist', this.hist ? '1' : '0'); }

  say(text: string, tone: '' | 'warn' = '', undo?: () => void) {
    this.message = { text, tone, undo };
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => (this.message = null), undo ? 9000 : 4500) as unknown as number;
  }
  /** Führt eine Änderung aus und meldet Fehler in der Statuszeile. */
  async run<T>(f: () => Promise<T>, done?: string): Promise<T | undefined> {
    try {
      const r = await f();
      if (done) this.say(done);
      return r;
    } catch (e) {
      this.say((e as Error).message, 'warn');
    }
  }
  async copy(text: string) {
    let ok = false;
    try { await navigator.clipboard.writeText(text); ok = true; } catch {
      // Ohne HTTPS gibt es keine Zwischenablage, dann der alte Weg.
      const t = document.createElement('textarea'), a = document.activeElement as HTMLElement | null;
      t.value = text; t.className = 'sr'; document.body.append(t); t.select();
      try { ok = document.execCommand('copy'); } catch { /* gesperrt */ }
      t.remove(); a?.focus({ preventScroll: true });
    }
    this.say(ok ? `${text} kopiert` : `Kopieren vom Browser gesperrt: ${text}`, ok ? '' : 'warn');
  }
  /** Eingeschaltetes Modul. */
  module(id: string) { return !!this.meta?.modules.some((m) => m.id === id && m.enabled); }
  confirm(title: string, text: string, ok: string, submit: () => Promise<unknown>) { this.form = { title, text, fields: [], ok, danger: true, submit }; }
}

export const app = new App();

/** Lädt Daten, sobald sich Pfad oder Bestand ändern. Alte Daten bleiben bis zur Antwort sichtbar. */
export function resource<T>(path: () => string | null) {
  let data = $state.raw<T | null>(null), error = $state<ApiError | null>(null), loaded = '', nudge = $state(0);
  let done: (() => void)[] = [];
  $effect(() => {
    const p = path();
    void app.revision;
    void nudge;
    if (!p) { data = null; return; }
    const c = new AbortController();
    get<T>(p, c.signal).then((d) => { data = d; error = null; loaded = p; }, (e) => { if (e.name !== 'AbortError') { error = e; if (loaded !== p) data = null; } }).finally(() => { if (!c.signal.aborted) { done.forEach((f) => f()); done = []; } });
    return () => c.abort();
  });
  return { get data() { return data; }, get error() { return error; }, /** Neu laden und warten, bis die Daten da sind. */ reload() { nudge++; return new Promise<void>((f) => done.push(f)); } };
}

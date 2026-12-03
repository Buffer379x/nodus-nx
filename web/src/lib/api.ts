/** Einziger Weg zum Server. */
export class ApiError extends Error {
  constructor(public status: number, public code: string, message: string, public field: string | null = null) {
    super(message);
  }
}

let token = '';
let onLogout = () => {};
export const setToken = (t: string | null) => (token = t ?? '');
export const whenLoggedOut = (f: () => void) => (onLogout = f);

async function call<T>(method: string, path: string, body?: unknown, signal?: AbortSignal, extra?: Record<string, string>): Promise<T> {
  const headers: Record<string, string> = { ...extra };
  if (method !== 'GET') headers['x-nodus-token'] = token;
  let data: BodyInit | undefined;
  if (body instanceof Blob) data = body;
  else if (body !== undefined) {
    headers['content-type'] = 'application/json';
    data = JSON.stringify(body);
  }
  let r: Response;
  try {
    r = await fetch('/api/v1' + path, { method, headers, body: data, signal, credentials: 'same-origin' });
  } catch (e) {
    if ((e as Error).name === 'AbortError') throw e;
    throw new ApiError(0, 'offline', 'Nodus.nx ist nicht erreichbar.');
  }
  if (r.ok) return r.status === 204 ? (undefined as T) : r.json();
  const e = await r.json().then((j) => j.error, () => null);
  const err = new ApiError(r.status, e?.code ?? 'http', e?.message ?? `Die Anfrage wurde abgelehnt (${r.status}).`, e?.field ?? null);
  if (err.code === 'login') onLogout();
  throw err;
}

export const get = <T>(p: string, signal?: AbortSignal) => call<T>('GET', p, undefined, signal);
export const post = <T = void>(p: string, b: unknown = {}, h?: Record<string, string>) => call<T>('POST', p, b, undefined, h);
/** Passwort einer Sicherung. Kopfzeilen vertragen nur ASCII. */
export const unlockHeader = (pw: string): Record<string, string> => (pw ? { 'x-nodus-unlock': encodeURIComponent(pw) } : {});
export const put = <T = void>(p: string, b: unknown) => call<T>('PUT', p, b);
export const patch = <T = void>(p: string, b: unknown) => call<T>('PATCH', p, b);
export const del = <T = void>(p: string) => call<T>('DELETE', p);
export const qs = (o: Record<string, string | number | boolean | undefined | null>) => {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(o)) if (v !== undefined && v !== null && v !== '' && v !== false) p.set(k, String(v));
  const s = p.toString();
  return s ? '?' + s : '';
};

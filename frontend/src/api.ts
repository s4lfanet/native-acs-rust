import { useCallback, useEffect, useRef, useState } from 'react';

export const storage = {
  get(area: 'localStorage' | 'sessionStorage', key: string) { try { return window[area].getItem(key); } catch { return null; } },
  set(area: 'localStorage' | 'sessionStorage', key: string, value: string) { try { window[area].setItem(key, value); } catch { /* penyimpanan diblokir */ } },
  del(area: 'localStorage' | 'sessionStorage', key: string) { try { window[area].removeItem(key); } catch { /* penyimpanan diblokir */ } },
};

const TOKEN_KEY = 'acs_token';
let token = storage.get('localStorage', TOKEN_KEY) || storage.get('sessionStorage', TOKEN_KEY) || '';
export const getToken = () => token;
/** Sesi akun tetap ada setelah tab atau browser ditutup; server yang menentukan kapan berakhir. */
export function setToken(next: string) {
  const old = token;
  token = next;
  storage.del('sessionStorage', TOKEN_KEY);
  if (next) storage.set('localStorage', TOKEN_KEY, next);
  // Tab lain mungkin sudah masuk lagi dengan sesi baru; jangan ikut terhapus.
  else if (storage.get('localStorage', TOKEN_KEY) === old) storage.del('localStorage', TOKEN_KEY);
}
/** Token mesin tidak pernah kedaluwarsa, jadi hanya disimpan selama tab ini terbuka. */
export function setMachineToken(next: string) {
  token = next;
  storage.set('sessionStorage', TOKEN_KEY, next);
}
/** Masuk atau keluar di satu tab berlaku di tab lain. */
addEventListener('storage', (e) => { if (e.key === TOKEN_KEY && (e.newValue ?? '') !== token) location.reload(); });
export const EXPIRED = 'acs:expired';

/* Beberapa bagian halaman membutuhkan data yang sama; permintaan GET yang masih berjalan dipakai bersama. */
const inflight = new Map<string, Promise<unknown>>();
export function api<T = unknown>(path: string, options: { method?: string; body?: unknown } = {}): Promise<T> {
  if (options.method && options.method !== 'GET') {
    // Bacaan yang dimulai sebelum perubahan tidak boleh dipakai untuk menampilkan hasilnya.
    inflight.clear();
    return request<T>(path, options).finally(() => inflight.clear());
  }
  const running = inflight.get(path);
  if (running) return running as Promise<T>;
  const next: Promise<T> = request<T>(path, options).finally(() => { if (inflight.get(path) === next) inflight.delete(path); });
  inflight.set(path, next);
  return next;
}

async function request<T>(path: string, { method = 'GET', body }: { method?: string; body?: unknown }): Promise<T> {
  const headers: Record<string, string> = { 'Content-Type': 'application/json' };
  if (token) headers.Authorization = 'Bearer ' + token;
  const res = await fetch('/api/v1' + path, { method, headers, body: body ? JSON.stringify(body) : undefined });
  const text = await res.text();
  let json: any = null;
  try { json = text ? JSON.parse(text) : null; } catch { /* bukan JSON */ }
  if (res.status === 401 && token && path !== '/auth/login') dispatchEvent(new Event(EXPIRED));
  if (!res.ok) throw new Error(json?.error || json?.message || (res.status === 401 ? 'Token atau kata sandi salah' : 'HTTP ' + res.status));
  return json as T;
}

export const AUTO_KEY = 'acs_auto';

/* Bilah atas memicu muat ulang semua data di halaman dan menampilkan waktu data terakhir. */
const REFRESH = 'acs:refresh', ACTIVITY = 'acs:activity';
let running = 0;
let latest: Date | null = null;
const note = (step: number, at?: Date) => { running += step; if (at) latest = at; dispatchEvent(new Event(ACTIVITY)); };
export const refreshAll = () => dispatchEvent(new Event(REFRESH));
export function useActivity() {
  const [state, setState] = useState({ at: latest, busy: running > 0 });
  useEffect(() => {
    const read = () => setState({ at: latest, busy: running > 0 });
    addEventListener(ACTIVITY, read);
    read();
    return () => removeEventListener(ACTIVITY, read);
  }, []);
  return state;
}

/* Muat data, ulangi tiap 15 detik bila diminta; tidak mengganggu saat pengguna sedang mengisi sesuatu. */
export function useLoad<T>(load: () => Promise<T>, deps: unknown[], watch = false) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState('');
  const [at, setAt] = useState<Date | null>(null);
  const seq = useRef(0);
  const loader = useRef(load);
  loader.current = load;
  const run = useCallback(async () => {
    const mine = ++seq.current;
    note(1);
    let done: Date | undefined;
    try {
      const next = await loader.current();
      if (mine === seq.current) { done = new Date(); setData(next); setError(''); setAt(done); }
    } catch (e) {
      if (mine === seq.current) setError((e as Error).message);
    }
    note(-1, done);
  }, []);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { setData(null); run(); return () => { seq.current++; }; }, deps);
  useEffect(() => { addEventListener(REFRESH, run); return () => removeEventListener(REFRESH, run); }, [run]);
  useEffect(() => {
    if (!watch) return;
    const id = setInterval(() => {
      const busy = document.querySelector('dialog[open]') || /^(INPUT|SELECT|TEXTAREA)$/.test(document.activeElement?.tagName || '');
      if (!busy && !document.hidden && storage.get('localStorage', AUTO_KEY) !== 'off') run();
    }, 15000);
    return () => clearInterval(id);
  }, [watch, run]);
  return { data, error, at, reload: run };
}

/* API mengirim UTC tanpa zona; tampilkan di zona perangkat (mis. WIB). */
function parseTime(v: string | null | undefined) {
  if (!v) return null;
  let s = v.replace(' ', 'T');
  if (!/(Z|[+-]\d\d:?\d\d)$/.test(s)) s += 'Z';
  const d = new Date(s);
  return Number.isNaN(d.getTime()) ? null : d;
}
const clock = new Intl.DateTimeFormat('id-ID', { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit', timeZoneName: 'short' });
export const exact = (v: string | null | undefined) => { const d = parseTime(v); return d ? clock.format(d) : '-'; };
export function ago(v: string | null | undefined) {
  const d = parseTime(v);
  if (!d) return '-';
  const s = Math.max(0, (Date.now() - d.getTime()) / 1000);
  if (s < 60) return 'baru saja';
  if (s < 3600) return Math.floor(s / 60) + ' menit lalu';
  if (s < 86400) return Math.floor(s / 3600) + ' jam lalu';
  return Math.floor(s / 86400) + ' hari lalu';
}

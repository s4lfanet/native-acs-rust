import { useState } from 'react';

export type Target = { device_key: string; serial: string; manufacturer: string; model: string; product_class: string; pppoe: string; online: boolean; pon: string | null; tags: string[] };
type Filters = { q: string; vendor: string; model: string; pon: string; tag: string; online: boolean };
const EMPTY: Filters = { q: '', vendor: '', model: '', pon: '', tag: '', online: false };
/** Nilai pilihan untuk modem yang datanya belum ada. */
const NONE = '-';
const PER = 100;
const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

function match(r: Target, f: Filters, skip?: keyof Filters) {
  const q = f.q.trim().toLowerCase();
  return (!q || [r.serial, r.pppoe, r.model, r.device_key].some((v) => v.toLowerCase().includes(q)))
    && (skip === 'vendor' || !f.vendor || same(r.manufacturer || NONE, f.vendor))
    && (skip === 'model' || !f.model || same(r.model || NONE, f.model))
    && (skip === 'pon' || !f.pon || (r.pon ?? NONE) === f.pon)
    && (skip === 'tag' || !f.tag || r.tags.includes(f.tag))
    && (!f.online || r.online);
}

/** Pilihan beserta jumlah modemnya; huruf besar/kecil dianggap sama. */
function options(rows: Target[], get: (r: Target) => string[], current: string) {
  const map = new Map<string, { value: string; n: number }>();
  for (const r of rows) for (const value of get(r)) {
    const hit = map.get(value.toLowerCase());
    if (hit) hit.n++; else map.set(value.toLowerCase(), { value, n: 1 });
  }
  if (current && !map.has(current.toLowerCase())) map.set(current.toLowerCase(), { value: current, n: 0 });
  return [...map.values()].sort((a, b) => a.value.localeCompare(b.value));
}

export function describe(f: Filters) {
  return [f.vendor && 'merek ' + f.vendor, f.model && 'model ' + f.model, f.pon && 'PON ' + (f.pon === NONE ? 'belum diketahui' : f.pon), f.tag && 'tag ' + f.tag, f.online && 'hanya yang aktif'].filter(Boolean).join(', ');
}

export function Picker({ rows, picked, onPick }: { rows: Target[]; picked: Set<string>; onPick: (next: Set<string>, filters: string) => void }) {
  const [f, setF] = useState(EMPTY);
  const [page, setPage] = useState(0);
  const change = (next: Partial<Filters>) => { setF({ ...f, ...next }); setPage(0); };
  const shown = rows.filter((r) => match(r, f));
  const pages = Math.max(1, Math.ceil(shown.length / PER)), at = Math.min(page, pages - 1);
  const hidden = picked.size - shown.filter((r) => picked.has(r.device_key)).length;
  const set = (list: Target[], on: boolean) => {
    const next = new Set(picked);
    for (const r of list) { if (on) next.add(r.device_key); else next.delete(r.device_key); }
    onPick(next, describe(f));
  };
  const select = (label: string, key: 'vendor' | 'model' | 'pon' | 'tag', all: string, get: (r: Target) => string[]) => {
    const base = rows.filter((r) => match(r, f, key));
    return (
      <label className="field">
        <span>{label}</span>
        <select value={f[key]} onChange={(e) => change(key === 'vendor' ? { vendor: e.target.value, model: '' } : { [key]: e.target.value })}>
          <option value="">{all} ({base.length})</option>
          {options(base, get, f[key]).map((o) => <option key={o.value} value={o.value}>{o.value === NONE ? 'Belum diketahui' : o.value} ({o.n})</option>)}
        </select>
      </label>
    );
  };
  return (
    <div>
      <div className="fields">
        <label className="field"><span>Cari</span><input type="search" placeholder="Serial, PPPoE, atau model" value={f.q} onChange={(e) => change({ q: e.target.value })} onKeyDown={(e) => { if (e.key === 'Enter') e.preventDefault(); }} /></label>
        {select('Merek', 'vendor', 'Semua merek', (r) => [r.manufacturer || NONE])}
        {select('Model', 'model', 'Semua model', (r) => [r.model || NONE])}
        {select('Jenis PON', 'pon', 'Semua jenis', (r) => [r.pon ?? NONE])}
        {select('Tag', 'tag', 'Semua', (r) => r.tags)}
      </div>
      <div className="checks">
        <label><input type="checkbox" checked={f.online} onChange={(e) => change({ online: e.target.checked })} />Hanya yang aktif</label>
      </div>
      <div className="actions">
        <button type="button" className="btn small primary" disabled={!shown.length} onClick={() => set(shown, true)}>Pilih semua ({shown.length})</button>
        <button type="button" className="btn small" disabled={!picked.size} onClick={() => onPick(new Set(), '')}>Kosongkan</button>
      </div>
      <p role="status"><strong>{picked.size} dipilih</strong> <span className="muted">· {shown.length} tampil dari {rows.length} modem{hidden > 0 ? ` · ${hidden} pilihan tersembunyi oleh saringan` : ''}</span></p>
      <ul className="picker">
        {shown.slice(at * PER, (at + 1) * PER).map((r) => (
          <li key={r.device_key}>
            <label>
              <input type="checkbox" checked={picked.has(r.device_key)} onChange={(e) => set([r], e.target.checked)} />
              <span><strong>{r.pppoe || r.serial}</strong><small>{[r.pppoe && r.serial, r.manufacturer, r.model, r.pon, r.online ? 'aktif' : 'tidak aktif'].filter(Boolean).join(' · ')}</small></span>
            </label>
          </li>
        ))}
        {!shown.length && <li className="muted">Tidak ada modem yang cocok.</li>}
      </ul>
      {pages > 1 && (
        <div className="actions">
          <button type="button" className="btn small" disabled={!at} onClick={() => setPage(at - 1)}>Sebelumnya</button>
          <span className="muted">Halaman {at + 1} dari {pages}</span>
          <button type="button" className="btn small" disabled={at + 1 >= pages} onClick={() => setPage(at + 1)}>Berikutnya</button>
        </div>
      )}
    </div>
  );
}

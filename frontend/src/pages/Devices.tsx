import { useEffect, useState, type FormEvent } from 'react';
import { Link, useNavigate, useSearchParams } from 'react-router-dom';
import { Search, SlidersHorizontal, Tag, Trash2, X } from 'lucide-react';
import { api, storage, useLoad } from '../api';
import { Card, DeviceTable, Loading, PageHead, Pager, Stale, Updated, useAsk, useMe } from '../ui';
import { FilterPanel, type Group, type TagCount } from '../devices/FilterPanel';
import { TagDialog, type Target } from '../devices/TagDialog';
import { describe, readFilters, type FilterKey, type Filters } from '../devices/filters';
import { REMOVE_TEXT, REMOVE_WORD } from '../devices/remove';
import type { Device, Overview } from '../types';

const SIZES = [50, 100, 200, 500, 1000];
const SIZE_KEY = 'acs_per_page';
/* Saringan dan posisi gulir daerah daftar, untuk dipulihkan saat kembali dari detail. */
let lastSearch = '';
let lastScroll = 0;
export const devicesPath = () => '/perangkat' + lastSearch;

const clean = (next: Record<string, string | undefined>) => Object.fromEntries(Object.entries(next).filter((e): e is [string, string] => !!e[1]));

export default function Devices() {
  const navigate = useNavigate();
  const { role } = useMe();
  const canEdit = role !== 'viewer', admin = role === 'admin';
  const ask = useAsk();
  const [params, setParams] = useSearchParams();
  const page = Number(params.get('page')) || 1, sort = params.get('sort') || '';
  const [per, setPer] = useState(() => { const n = Number(storage.get('localStorage', SIZE_KEY)); return SIZES.includes(n) ? n : SIZES[0]; });
  const filters = readFilters(params);
  const key = new URLSearchParams(filters).toString();
  const [text, setText] = useState(filters.q ?? '');
  const [open, setOpen] = useState(false);
  const [picked, setPicked] = useState<Map<string, string[]>>(new Map());
  const [target, setTarget] = useState<Target | null>(null);
  const [message, setMessage] = useState('');
  const [problem, setProblem] = useState('');
  const { data, error, at, reload } = useLoad(() => {
    const p = new URLSearchParams(clean({ ...filters, sort, per_page: String(per), page: String(page) }));
    return Promise.all([
      api<{ devices: Device[]; total: number }>('/devices?' + p), api<Overview>('/overview'),
      api<{ tags: TagCount[] }>('/tags').catch(() => ({ tags: [] })), api<{ groups: Group[] }>('/device-facets'),
    ]);
  }, [page, key, sort, per], true);
  const search_ = params.toString();
  useEffect(() => { setText(filters.q ?? ''); }, [filters.q]);
  useEffect(() => { setPicked(new Map()); setMessage(''); setProblem(''); }, [key]);
  useEffect(() => {
    const next = search_ ? '?' + search_ : '';
    if (next !== lastSearch) { lastSearch = next; lastScroll = 0; }
  }, [search_]);
  const loaded = !!data;
  useEffect(() => { if (loaded && lastScroll) { scrollTo(0, lastScroll); lastScroll = 0; } }, [loaded]);

  const resize = (n: number) => {
    storage.set('localStorage', SIZE_KEY, String(n));
    setPer(n);
    setParams(clean({ ...filters, sort }));
  };
  const change = (next: Filters) => setParams(clean({ ...filters, ...next, sort }));
  const search = (e: FormEvent) => { e.preventDefault(); change({ q: text.trim() }); };
  const openDevice = (id: string) => { lastScroll = scrollY; navigate('/perangkat/' + encodeURIComponent(id)); };
  const d = data?.[1].devices, devices = data?.[0].devices ?? [], total = data?.[0].total ?? 0, tags = data?.[2].tags ?? [];
  const presence = filters.presence ?? '';
  const inPanel = Object.keys(filters).filter((k) => k !== 'q' && k !== 'presence').length, active = Object.entries(filters).filter(([k]) => k !== 'presence') as [FilterKey, string][];

  const pick = (rows: Device[], on: boolean) => {
    const next = new Map(picked);
    for (const r of rows) { if (on) next.set(r.device_key, r.tags ?? []); else next.delete(r.device_key); }
    setPicked(next);
  };
  const tagPicked = () => setTarget({ title: `Tag untuk ${picked.size} modem`, count: picked.size, devices: [...picked.keys()], tags: [...new Set([...picked.values()].flat())].sort() });
  const tagAll = () => setTarget({ title: `Tag untuk ${total} modem hasil saringan`, count: total, filter: filters, tags: tags.map((t) => t.tag) });
  const tagOne = (r: Device) => setTarget({ title: `Tag ${r.serial_number}`, count: 1, devices: [r.device_key], tags: r.tags ?? [] });
  const done = (text_?: string) => { setTarget(null); if (text_) { setMessage(text_); setPicked(new Map()); reload(); } };

  const remove = async (what: string, count: number, target: { devices: string[] } | { filter: Filters }) => {
    const answer = await ask({ title: `Hapus ${what} dari ACS?`, text: REMOVE_TEXT, ok: 'Hapus', danger: true, word: count > 1 ? REMOVE_WORD : undefined });
    if (!answer) return;
    try {
      const r = await api<{ removed: number }>('/devices/delete', { method: 'POST', body: { ...target, expect: count, confirm: REMOVE_WORD } });
      setProblem(''); done(`${r.removed} modem dihapus dari ACS.`);
    } catch (e) { setMessage(''); setProblem((e as Error).message); reload(); }
  };

  return (
    <>
      <PageHead title="Perangkat" sub={<Updated at={at} />} />
      <div className="toolbar">
        <nav className="segmented" aria-label="Saring status">
          {([['', 'Semua', d?.total], ['active', 'Aktif', d?.online], ['stale', 'Terlambat', d?.stale], ['offline', 'Offline', d?.offline]] as const).map(([value, label, n]) => (
            <Link key={value} to={{ search: new URLSearchParams(clean({ ...filters, presence: value, sort })).toString() }} aria-current={value === presence}>{label} <small>{n}</small></Link>
          ))}
        </nav>
        <form className="search" onSubmit={search} role="search">
          <Search size={16} aria-hidden="true" />
          <input type="search" aria-label="Cari perangkat" placeholder="Serial, MAC, model, IP, PPPoE, atau SSID" value={text} onChange={(e) => setText(e.target.value)} />
        </form>
        <button type="button" className="btn" aria-expanded={open} aria-controls="saringan" onClick={() => setOpen(!open)}><SlidersHorizontal size={16} aria-hidden="true" />Saringan{inPanel > 0 && ` (${inPanel})`}</button>
        <div><select aria-label="Urutkan" value={sort} onChange={(e) => setParams(clean({ ...filters, sort: e.target.value }))}>
          <option value="">Urutan daftar</option>
          <option value="inform">Inform terbaru</option>
          <option value="rx">Redaman terburuk</option>
        </select></div>
      </div>
      {open && data && <FilterPanel groups={data[3].groups} tags={tags} value={filters} change={change} />}
      {active.length > 0 && (
        <div className="tagrow applied" aria-label="Saringan aktif">
          {active.map(([k, v]) => <span className="tag" key={k}>{describe(k, v)}<button type="button" className="ghost" aria-label={'Hapus saringan ' + describe(k, v)} onClick={() => change({ [k]: '' })}><X size={12} /></button></span>)}
          <button type="button" className="btn small" onClick={() => { setText(''); setParams(clean({ sort })); }}>Reset saringan</button>
        </div>
      )}
      {message && <p className="msg ok" role="status">{message}</p>}
      {problem && <p className="msg bad" role="alert">{problem}</p>}
      {!data ? <Loading error={error} retry={reload} /> : (
        <>
          <Stale error={error} at={at} retry={reload} />
          {canEdit && total > 0 && (
            <div className="selection">
              <label className="check"><input type="checkbox" checked={devices.every((r) => picked.has(r.device_key))} onChange={(e) => pick(devices, e.target.checked)} />{picked.size ? `${picked.size} dipilih` : 'Pilih semua di halaman ini'}</label>
              {picked.size > 0 && <button type="button" className="btn small primary" onClick={tagPicked}><Tag size={14} aria-hidden="true" />Atur tag</button>}
              {admin && picked.size > 0 && <button type="button" className="btn small danger" onClick={() => remove(`${picked.size} modem`, picked.size, { devices: [...picked.keys()] })}><Trash2 size={14} aria-hidden="true" />Hapus</button>}
              {!picked.size && (active.length > 0 || presence) && <button type="button" className="btn small" onClick={tagAll}><Tag size={14} aria-hidden="true" />Atur tag {total} hasil saringan</button>}
              {admin && !picked.size && (active.length > 0 || presence) && <button type="button" className="btn small danger" onClick={() => remove(`${total} modem hasil saringan`, total, { filter: filters })}><Trash2 size={14} aria-hidden="true" />Hapus {total} hasil saringan</button>}
            </div>
          )}
          <Card flush><DeviceTable devices={devices} onOpen={openDevice} onTag={canEdit ? tagOne : undefined} onRemove={admin ? (r) => remove(r.serial_number, 1, { devices: [r.device_key] }) : undefined} pick={canEdit ? { has: (k) => picked.has(k), toggle: (r, on) => pick([r], on) } : undefined} empty={active.length || presence ? 'Tidak ada modem yang cocok dengan saringan ini.' : 'Belum ada modem yang melapor.'} /></Card>
          <Pager page={page} per={per} total={total} sizes={SIZES} resize={resize} go={(n) => setParams(clean({ ...filters, sort, page: n > 1 ? String(n) : '' }))} />
        </>
      )}
      {target && <TagDialog target={target} suggestions={tags.map((t) => t.tag)} close={done} />}
    </>
  );
}

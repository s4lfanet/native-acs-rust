import { useEffect, useState, type FormEvent } from 'react';
import { Link, useNavigate, useSearchParams } from 'react-router-dom';
import { RotateCw, Search } from 'lucide-react';
import { api, useLoad } from '../api';
import { Card, DeviceTable, Loading, PageHead, Pager, Stale, clockTime } from '../ui';
import type { Device, Overview } from '../types';

const PER = 50;
/* Saringan dan posisi gulir daerah daftar, untuk dipulihkan saat kembali dari detail. */
let lastSearch = '';
let lastScroll = 0;
export const devicesPath = () => '/perangkat' + lastSearch;

export default function Devices() {
  const navigate = useNavigate();
  const [params, setParams] = useSearchParams();
  const page = Number(params.get('page')) || 1, status = params.get('status') || '', q = params.get('q') || '', tag = params.get('tag') || '', sort = params.get('sort') || '';
  const [text, setText] = useState(q);
  const { data, error, at, reload } = useLoad(() => {
    const p = new URLSearchParams({ per_page: String(PER), page: String(page) });
    if (status) p.set('presence', status);
    if (q) p.set('q', q);
    if (tag) p.set('tag', tag);
    if (sort) p.set('sort', sort);
    return Promise.all([api<{ devices: Device[]; total: number }>('/devices?' + p), api<Overview>('/overview'), api<{ tags: { tag: string; count: number }[] }>('/tags').catch(() => ({ tags: [] }))]);
  }, [page, status, q, tag, sort], true);
  const search_ = params.toString();
  useEffect(() => { setText(q); }, [q]);
  useEffect(() => {
    const next = search_ ? '?' + search_ : '';
    if (next !== lastSearch) { lastSearch = next; lastScroll = 0; }
  }, [search_]);
  const loaded = !!data;
  useEffect(() => { if (loaded && lastScroll) { scrollTo(0, lastScroll); lastScroll = 0; } }, [loaded]);

  const link = (next: Record<string, string>) => Object.fromEntries(Object.entries(next).filter(([, v]) => v));
  const search = (e: FormEvent) => { e.preventDefault(); setParams(link({ q: text.trim(), status, tag, sort })); };
  const open = (key: string) => { lastScroll = scrollY; navigate('/perangkat/' + encodeURIComponent(key)); };
  const d = data?.[1].devices;
  return (
    <>
      <PageHead title="Perangkat" sub={at ? 'Diperbarui pukul ' + clockTime(at) : 'Modem yang terdaftar di server ini'} />
      <div className="toolbar">
        <form className="search" onSubmit={search} role="search">
          <Search size={16} aria-hidden="true" />
          <input type="search" aria-label="Cari perangkat" placeholder="Serial, MAC, model, IP, PPPoE, atau SSID" value={text} onChange={(e) => setText(e.target.value)} />
        </form>
        {data && data[2].tags.length > 0 && (
          <div><select aria-label="Saring tag" value={tag} onChange={(e) => setParams(link({ q, status, tag: e.target.value, sort }))}>
            <option value="">Semua tag</option>
            {data[2].tags.map((t) => <option key={t.tag} value={t.tag}>{t.tag} ({t.count})</option>)}
          </select></div>
        )}
        <div><select aria-label="Urutkan" value={sort} onChange={(e) => setParams(link({ q, status, tag, sort: e.target.value }))}>
          <option value="">Urutan daftar</option>
          <option value="inform">Inform terbaru</option>
          <option value="rx">Redaman terburuk</option>
        </select></div>
        {(q || status || tag) && <button type="button" className="btn" onClick={() => { setText(''); setParams({}); }}>Reset saringan</button>}
        <button type="button" className="btn grow" onClick={reload}><RotateCw size={16} aria-hidden="true" />Muat ulang</button>
      </div>
      <nav className="tabs" aria-label="Saring status">
        {([['', 'Semua', d?.total], ['active', 'Aktif', d?.online], ['stale', 'Lama diam', d?.stale], ['offline', 'Offline', d?.offline]] as const).map(([key, label, n]) => (
          <Link key={key} to={{ search: new URLSearchParams(link({ status: key, q, tag, sort })).toString() }} aria-current={key === status}>{label} <small>{n}</small></Link>
        ))}
      </nav>
      {!data ? <Loading error={error} retry={reload} /> : (
        <>
          <Stale error={error} at={at} retry={reload} />
          <Card flush><DeviceTable devices={data[0].devices} onOpen={open} empty={q || status || tag ? 'Tidak ada modem yang cocok dengan saringan ini.' : 'Belum ada modem yang melapor.'} /></Card>
          <Pager page={page} per={PER} total={data[0].total} go={(n) => setParams(link({ q, status, tag, sort, page: n > 1 ? String(n) : '' }))} />
        </>
      )}
    </>
  );
}

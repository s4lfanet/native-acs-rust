import { useState, type FormEvent } from 'react';
import { Link, useNavigate, useSearchParams } from 'react-router-dom';
import { Search } from 'lucide-react';
import { api, useLoad } from '../api';
import { Card, DeviceTable, Loading, PageHead, Pager } from '../ui';
import type { Device, Overview } from '../types';

const PER = 50;

export default function Devices() {
  const navigate = useNavigate();
  const [params, setParams] = useSearchParams();
  const page = Number(params.get('page')) || 1, status = params.get('status') || '', q = params.get('q') || '', tag = params.get('tag') || '';
  const [text, setText] = useState(q);
  const { data, error } = useLoad(() => {
    const p = new URLSearchParams({ per_page: String(PER), page: String(page) });
    if (status) p.set('presence', status);
    if (q) p.set('q', q);
    if (tag) p.set('tag', tag);
    return Promise.all([api<{ devices: Device[]; total: number }>('/devices?' + p), api<Overview>('/overview'), api<{ tags: { tag: string; count: number }[] }>('/tags').catch(() => ({ tags: [] }))]);
  }, [page, status, q, tag], true);
  const link = (next: Record<string, string>) => Object.fromEntries(Object.entries(next).filter(([, v]) => v));
  const search = (e: FormEvent) => { e.preventDefault(); setParams(link({ q: text.trim(), status, tag })); };
  const d = data?.[1].devices;
  return (
    <>
      <PageHead title="Perangkat" sub="Modem yang terdaftar di server ini" />
      <div className="toolbar">
        <nav className="tabs" aria-label="Saring status">
          {([['', 'Semua', d?.total], ['active', 'Aktif', d?.online], ['stale', 'Lama diam', d?.stale], ['offline', 'Offline', d?.offline]] as const).map(([key, label, n]) => (
            <Link key={key} to={{ search: new URLSearchParams(link({ status: key, q, tag })).toString() }} aria-current={key === status}>{label} <small>{n}</small></Link>
          ))}
        </nav>
        {data && data[2].tags.length > 0 && (
          <select className="tagfilter" aria-label="Saring tag" value={tag} onChange={(e) => setParams(link({ q, status, tag: e.target.value }))}>
            <option value="">Semua tag</option>
            {data[2].tags.map((t) => <option key={t.tag} value={t.tag}>{t.tag} ({t.count})</option>)}
          </select>
        )}
        <form className="search" onSubmit={search} role="search">
          <Search size={16} aria-hidden="true" />
          <input type="search" aria-label="Cari perangkat" placeholder="Serial, MAC, model, atau IP" value={text} onChange={(e) => setText(e.target.value)} />
        </form>
      </div>
      {!data ? <Loading error={error} /> : (
        <>
          <Card flush><DeviceTable devices={data[0].devices} onOpen={(k) => navigate('/perangkat/' + encodeURIComponent(k))} empty="Tidak ada modem yang cocok." /></Card>
          <Pager page={page} per={PER} total={data[0].total} go={(n) => setParams(link({ q, status, tag, page: n > 1 ? String(n) : '' }))} />
        </>
      )}
    </>
  );
}

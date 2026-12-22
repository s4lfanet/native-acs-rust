import { useMemo, useState } from 'react';
import { ArrowLeft, ChevronDown, ChevronRight, Folder, Hash, X } from 'lucide-react';
import { Badge, Card, Empty, Pager } from '../ui';
import type { Param } from '../types';
import { Copyable } from './Copy';

const PER = 100;
type Node = { path: string; name: string; children: Map<string, Node>; leaves: Param[] };
const node = (path: string, name: string): Node => ({ path, name, children: new Map(), leaves: [] });

function build(parameters: Param[]) {
  const root = node('', 'Semua');
  const index = new Map<string, Node>([['', root]]);
  for (const p of parameters) {
    const parts = p.path.split('.');
    let at = root;
    for (const part of parts.slice(0, -1)) {
      let next = at.children.get(part);
      if (!next) {
        next = node(at.path + part + '.', part);
        at.children.set(part, next);
        index.set(next.path, next);
      }
      at = next;
    }
    at.leaves.push(p);
  }
  return { root, index };
}
const leafName = (path: string) => path.slice(path.lastIndexOf('.') + 1);
const sorted = (n: Node) => [...n.children.values()].sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }));

export function ParamExplorer({ parameters, canOperate, onEdit, onRead }: { parameters: Param[]; canOperate: boolean; onEdit: (p: Param) => void; onRead: (path: string) => void }) {
  const { root, index } = useMemo(() => build(parameters), [parameters]);
  // Satu objek akar (InternetGatewayDevice. atau Device.) langsung dibuka.
  const first = root.children.size === 1 ? sorted(root)[0].path : '';
  const [cwd, setCwd] = useState(first);
  const [open, setOpen] = useState<Set<string>>(() => new Set(first ? [first] : []));
  const [selected, setSelected] = useState('');
  const [filter, setFilter] = useState('');
  const [page, setPage] = useState(1);

  const here = index.get(cwd) ?? root;
  const needle = filter.trim().toLowerCase();
  const leaves = needle ? parameters.filter((p) => (p.path + ' ' + (p.value ?? '')).toLowerCase().includes(needle)) : here.leaves;
  const current = parameters.find((p) => p.path === selected);
  const go = (path: string) => { setCwd(path); setPage(1); setSelected(''); setFilter(''); };
  const toggle = (path: string) => setOpen((old) => { const next = new Set(old); if (!next.delete(path)) next.add(path); return next; });
  const crumbs = here.path.split('.').filter(Boolean).map((name, i, all) => ({ name, path: all.slice(0, i + 1).join('.') + '.' }));

  const tree = (n: Node) => (
    <ul>{sorted(n).map((c) => (
      <li key={c.path}>
        <div className="tree-row">
          {c.children.size ? <button type="button" className="ghost" aria-label={(open.has(c.path) ? 'Ciutkan ' : 'Lebarkan ') + c.name} aria-expanded={open.has(c.path)} onClick={() => toggle(c.path)}>{open.has(c.path) ? <ChevronDown size={14} aria-hidden="true" /> : <ChevronRight size={14} aria-hidden="true" />}</button> : <span className="ghost" />}
          <button type="button" aria-current={c.path === cwd} onClick={() => { go(c.path); setOpen((old) => new Set(old).add(c.path)); }}>{c.name}</button>
        </div>
        {open.has(c.path) && tree(c)}
      </li>
    ))}</ul>
  );

  return (
    <Card title="Parameter" aside={<span className="muted">{parameters.length >= 5000 ? '5.000 pertama' : parameters.length + ' parameter'}</span>} flush>
      <div className="pad">
        <input type="search" aria-label="Cari parameter" placeholder="Cari path atau nilai, mis. SSID, PPPoE, Uptime" value={filter} onChange={(e) => { setFilter(e.target.value); setPage(1); setSelected(''); }} />
      </div>
      {!parameters.length ? <Empty>Modem belum melaporkan parameter.</Empty> : (
        <div className={'explorer' + (current ? ' picked' : '')}>
          <nav className="tree" aria-label="Pohon parameter">{tree(root)}</nav>
          <div className="nodes">
            {!needle && (
              <div className="crumbs">
                {cwd && <button type="button" className="only-narrow" aria-label="Kembali satu tingkat" onClick={() => go(crumbs.at(-2)?.path ?? '')}><ArrowLeft size={16} aria-hidden="true" /></button>}
                <button type="button" aria-current={!cwd} onClick={() => go('')}>Semua</button>
                {crumbs.map((c) => <button type="button" key={c.path} aria-current={c.path === cwd} onClick={() => go(c.path)}>{c.name}</button>)}
                {cwd && <Copyable value={cwd} what="path"><span className="sr-only">{cwd}</span></Copyable>}
              </div>
            )}
            {!needle && here.children.size > 0 && (
              <ul className="leaves branches">{sorted(here).map((c) => (
                <li key={c.path}><button type="button" onClick={() => { go(c.path); setOpen((old) => new Set(old).add(here.path)); }}><Folder size={16} aria-hidden="true" /><span className="mono">{c.name}</span><ChevronRight size={16} aria-hidden="true" /></button></li>
              ))}</ul>
            )}
            <ul className="leaves">{leaves.slice((page - 1) * PER, page * PER).map((p) => (
              <li key={p.path}><button type="button" aria-current={p.path === selected} onClick={() => setSelected(p.path)}>
                <Hash size={14} aria-hidden="true" /><span className="mono">{needle ? p.path : leafName(p.path)}</span><span className="mono val">{p.value || '-'}</span><small className="muted">{p.writable ? 'bisa ditulis' : p.writable === false ? 'hanya baca' : ''}</small>
              </button></li>
            ))}</ul>
            {needle && !leaves.length && <Empty>Tidak ada parameter yang cocok.</Empty>}
            {leaves.length > PER && <div className="pad"><Pager page={page} per={PER} total={leaves.length} go={setPage} /></div>}
          </div>
          {current && (
            <div className="paramdetail" role="region" aria-label="Rincian parameter">
              <button type="button" className="btn only-narrow" onClick={() => setSelected('')}><ArrowLeft size={16} aria-hidden="true" />Kembali ke daftar</button>
              <div className="panelhead"><h2>{leafName(current.path)}</h2><button type="button" className="ghost not-phone" aria-label="Tutup rincian" onClick={() => setSelected('')}><X size={16} aria-hidden="true" /></button></div>
              <dl>
                <div><dt>Path</dt><dd className="mono"><Copyable value={current.path} what="path" /></dd></div>
                <div><dt>Nilai</dt><dd className="mono">{current.value ? <Copyable value={current.value} what="nilai" /> : '-'}</dd></div>
                <div><dt>Tipe</dt><dd className="mono">{(current.type || '-').replace('xsd:', '')}</dd></div>
                <div><dt>Akses</dt><dd><Badge kind={current.writable ? 'active' : ''}>{current.writable === false ? 'Hanya baca' : current.writable ? 'Bisa ditulis' : 'Belum diketahui'}</Badge></dd></div>
              </dl>
              {canOperate && (
                <div className="actions save">
                  {current.writable !== false && <button type="button" className="btn primary" onClick={() => onEdit(current)}>Ubah nilai</button>}
                  <button type="button" className="btn" onClick={() => onRead(current.path)}>Baca ulang dari modem</button>
                </div>
              )}
            </div>
          )}
          {!current && <p className="paramdetail muted only-wide">Pilih parameter untuk melihat nilai lengkap, tipe, dan hak tulisnya.</p>}
        </div>
      )}
    </Card>
  );
}

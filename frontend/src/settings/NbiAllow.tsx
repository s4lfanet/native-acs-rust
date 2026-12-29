import { useEffect, useState, type FormEvent } from 'react';
import { api } from '../api';
import { useAsk } from '../ui';

type Entry = { cidr: string; note: string };
type Source = { ip: string; count: number; seconds_ago: number; allowed: boolean };
type Data = { enabled: boolean; entries: Entry[]; sources: Source[] };

const ago = (s: number) => s < 60 ? `${s} dtk lalu` : s < 3600 ? `${Math.floor(s / 60)} mnt lalu` : `${Math.floor(s / 3600)} jam lalu`;

export default function NbiAllow() {
  const ask = useAsk();
  const [data, setData] = useState<Data | null>(null);
  const [cidr, setCidr] = useState('');
  const [note, setNote] = useState('');
  const [error, setError] = useState('');
  const load = () => api<Data>('/settings/nbi/allow').then(d => { setData(d); setError(''); }).catch((e: Error) => setError(e.message));
  useEffect(() => { load(); }, []);
  const save = async (enabled: boolean, entries: Entry[]) => {
    try { setData(await api<Data>('/settings/nbi/allow', { method: 'PUT', body: { enabled, entries } })); setError(''); return true; }
    catch (e) { setError((e as Error).message); return false; }
  };
  if (!data) return error ? <p className="msg bad" role="alert">{error}</p> : null;
  const toggle = async (on: boolean) => {
    if (on && !await ask({ title: 'Batasi akses NBI?', text: data.entries.length ? 'Hanya alamat di daftar yang bisa memakai NBI. Aplikasi lain ditolak.' : 'Daftar masih kosong: semua aplikasi di luar server ini akan ditolak, termasuk Salfanet Radius.', ok: 'Batasi', danger: true })) return;
    save(on, data.entries);
  };
  const add = async (e: FormEvent) => {
    e.preventDefault();
    if (await save(data.enabled, [...data.entries, { cidr, note }])) { setCidr(''); setNote(''); }
  };
  return (
    <>
      <h3>IP yang boleh mengakses NBI</h3>
      <label><input type="checkbox" checked={data.enabled} onChange={e => toggle(e.target.checked)} /> Batasi ke daftar ini</label>
      <p className="muted">{data.enabled ? 'Selain daftar ini ditolak.' : 'Mati: semua alamat boleh, asal kata sandinya benar.'} Program di server ACS sendiri selalu boleh.</p>
      {data.entries.map(x => (
        <div className="actions" key={x.cidr}>
          <code>{x.cidr}</code><span className="muted">{x.note}</span>
          <button type="button" className="btn small danger" onClick={() => save(data.enabled, data.entries.filter(y => y.cidr !== x.cidr))}>Hapus</button>
        </div>
      ))}
      <form onSubmit={add} className="actions">
        <label>IP atau jaringan<input required value={cidr} onChange={e => setCidr(e.target.value)} placeholder="192.168.54.10 atau 10.8.0.0/24" /></label>
        <label>Keterangan<input value={note} maxLength={60} onChange={e => setNote(e.target.value)} placeholder="Salfanet Radius" /></label>
        <button type="submit" className="btn">Tambah</button>
      </form>
      <h3>Yang belakangan mengakses</h3>
      {!data.sources.length && <p className="muted">Belum ada akses sejak layanan dijalankan.</p>}
      {data.sources.map(s => (
        <div className="actions" key={s.ip}>
          <code>{s.ip}</code><span className="muted">{s.count}x, {ago(s.seconds_ago)}</span>
          {s.allowed ? <span className="muted">diizinkan</span> : <button type="button" className="btn small" onClick={() => save(data.enabled, [...data.entries, { cidr: s.ip, note: '' }])}>Izinkan</button>}
        </div>
      ))}
      <div className="actions"><button type="button" className="btn small" onClick={load}>Muat ulang</button></div>
      {error && <p className="msg bad" role="alert">{error}</p>}
    </>
  );
}

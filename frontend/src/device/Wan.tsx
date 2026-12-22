import { useState, type FormEvent } from 'react';
import { Trash2 } from 'lucide-react';
import { api, useLoad } from '../api';
import { Badge, Card, Empty, Field, useAsk } from '../ui';

type Wan = { object: string; name: string; kind: string; connection_type: string; vlan: string; service: string; status: string; ip: string; enabled: boolean; locked: string };
type Data = { can_add: boolean; wans: Wan[] };
const MODES = new Map([['pppoe', 'PPPoE (routed)'], ['dhcp', 'IP DHCP (routed)'], ['bridge', 'Bridge']]);
const EMPTY = { mode: 'pppoe', vlan: '', username: '', password: '' };

export default function WanList({ deviceKey, canEdit, onQueued }: { deviceKey: string; canEdit: boolean; onQueued: () => void }) {
  const path = `/devices/${encodeURIComponent(deviceKey)}/wans`;
  const { data, reload } = useLoad(() => api<Data>(path), [deviceKey], true);
  const ask = useAsk();
  const [form, setForm] = useState(EMPTY);
  const [note, setNote] = useState<{ text: string; tone: string } | null>(null);
  if (!data || (!data.wans.length && !data.can_add)) return null;
  const set = (key: keyof typeof EMPTY) => (e: { target: { value: string } }) => setForm({ ...form, [key]: e.target.value });
  const send = async (url: string, body: unknown, done: string) => {
    try {
      await api(url, { method: 'POST', body });
      setNote({ text: done, tone: 'ok' }); reload(); onQueued();
      return true;
    } catch (e) { setNote({ text: (e as Error).message, tone: 'bad' }); return false; }
  };
  const add = async (e: FormEvent) => {
    e.preventDefault();
    if (!await ask({ title: `Tambah WAN ${MODES.get(form.mode)} VLAN ${form.vlan}?`, text: 'Konfigurasi modem sungguhan akan diubah.', ok: 'Tambah WAN' })) return;
    if (await send(path, { ...form, vlan: Number(form.vlan) }, 'WAN sedang dibuat; hasil akhirnya ada di tab Otomasi')) setForm(EMPTY);
  };
  const remove = async (w: Wan) => {
    if (!await ask({ title: `Hapus ${w.name || w.kind}?`, text: 'Layanan pelanggan di WAN ini terputus dan pengaturannya hilang. Tidak bisa dibatalkan.', ok: 'Hapus WAN', danger: true })) return;
    send(path + '/delete', { object: w.object }, 'Penghapusan masuk antrean');
  };
  return (
    <Card title="Koneksi WAN">
      {data.wans.map((w) => (
        <div className="row" key={w.object}>
          <div>
            <strong>{w.name || `${w.kind} tanpa nama`}</strong> {!w.enabled && <Badge kind="stale">nonaktif</Badge>}
            <div className="muted">{[w.kind, w.connection_type, w.vlan && 'VLAN ' + w.vlan, w.service, w.ip, w.status].filter(Boolean).join(', ')}</div>
            {canEdit && w.locked && <div className="muted">Tidak bisa dihapus: {w.locked}.</div>}
          </div>
          {canEdit && !w.locked && <button type="button" className="btn icon" aria-label={`Hapus WAN ${w.name}`} onClick={() => remove(w)}><Trash2 size={16} /></button>}
        </div>
      ))}
      {!data.wans.length && <Empty>Belum ada koneksi WAN.</Empty>}
      {canEdit && data.can_add && (
        <form className="formrow divided" onSubmit={add}>
          <Field label="Mode WAN baru"><select value={form.mode} onChange={set('mode')}>{[...MODES].map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select></Field>
          <Field label="VLAN"><input type="number" min={1} max={4094} required value={form.vlan} onChange={set('vlan')} /></Field>
          {form.mode === 'pppoe' && <>
            <Field label="Nama pengguna PPPoE"><input required maxLength={64} autoComplete="off" value={form.username} onChange={set('username')} /></Field>
            <Field label="Kata sandi PPPoE"><input type="password" required maxLength={64} autoComplete="new-password" value={form.password} onChange={set('password')} /></Field>
          </>}
          <button type="submit" className="btn">Tambah WAN</button>
        </form>
      )}
      {note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
    </Card>
  );
}

import { useState, type FormEvent } from 'react';
import { Trash2 } from 'lucide-react';
import { api, useLoad } from '../api';
import { Card, Field, useAsk } from '../ui';

type Connection = { base: string; label: string };
type Mapping = { object: string; base: string; external_port: string; internal_port: string; protocol: string; client: string; description: string; enabled: boolean };
type Data = { connections: Connection[]; mappings: Mapping[] };
const EMPTY = { base: '', external_port: '', internal_port: '', client: '', protocol: 'TCP', description: '' };

export default function PortForward({ deviceKey, canEdit, onQueued }: { deviceKey: string; canEdit: boolean; onQueued: () => void }) {
  const path = `/devices/${encodeURIComponent(deviceKey)}/port-forwards`;
  const { data, reload } = useLoad(() => api<Data>(path), [deviceKey], true);
  const ask = useAsk();
  const [form, setForm] = useState(EMPTY);
  const [note, setNote] = useState<{ text: string; tone: string } | null>(null);
  if (!data?.connections.length) return null;
  const base = form.base || data.connections[0].base;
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
    if (!await ask({ title: `Buka port ${form.external_port} ke ${form.client}?`, text: 'Layanan di alamat itu bisa dijangkau dari sisi WAN.', ok: 'Buka port', danger: true })) return;
    const body = { ...form, base, external_port: Number(form.external_port), internal_port: Number(form.internal_port || form.external_port) };
    if (await send(path, body, 'Diproses bertahap; muncul di daftar setelah modem mengonfirmasi')) setForm(EMPTY);
  };
  const remove = async (m: Mapping) => {
    if (!await ask({ title: `Hapus port ${m.external_port}/${m.protocol}?`, ok: 'Hapus', danger: true })) return;
    send(path + '/delete', { object: m.object }, 'Penghapusan masuk antrean');
  };
  const label = (b: string) => data.connections.find((c) => c.base === b)?.label ?? b;
  return (
    <Card title="Port forwarding">
      {data.mappings.map((m) => (
        <div className="row" key={m.object}>
          <div>
            <strong className="mono">{m.external_port}/{m.protocol}</strong> <span className="mono">ke {m.client}:{m.internal_port}</span>
            <div className="muted">{[m.description, label(m.base), m.enabled ? '' : 'nonaktif'].filter(Boolean).join(', ')}</div>
          </div>
          {canEdit && <button type="button" className="btn icon" aria-label={`Hapus port ${m.external_port}`} onClick={() => remove(m)}><Trash2 size={16} /></button>}
        </div>
      ))}
      {!data.mappings.length && <p className="muted">Belum ada port yang diteruskan.</p>}
      {canEdit && (
        <form className="formrow divided" onSubmit={add}>
          {data.connections.length > 1 && <Field label="Koneksi WAN"><select value={base} onChange={set('base')}>{data.connections.map((c) => <option key={c.base} value={c.base}>{c.label}</option>)}</select></Field>}
          <Field label="Port luar"><input type="number" min={1} max={65535} required value={form.external_port} onChange={set('external_port')} /></Field>
          <Field label="IP tujuan di LAN"><input required placeholder="192.168.1.10" value={form.client} onChange={set('client')} /></Field>
          <Field label="Port tujuan"><input type="number" min={1} max={65535} placeholder="sama" value={form.internal_port} onChange={set('internal_port')} /></Field>
          <Field label="Protokol"><select value={form.protocol} onChange={set('protocol')}><option>TCP</option><option>UDP</option></select></Field>
          <Field label="Keterangan"><input maxLength={32} value={form.description} onChange={set('description')} /></Field>
          <button type="submit" className="btn">Tambah</button>
        </form>
      )}
      {note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
    </Card>
  );
}

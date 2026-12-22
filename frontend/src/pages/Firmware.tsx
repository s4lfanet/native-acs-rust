import { useRef, useState, type FormEvent } from 'react';
import { Trash2 } from 'lucide-react';
import { api, getToken, useLoad } from '../api';
import { Card, Empty, Field, Loading, PageHead, Time, useAsk } from '../ui';

export type Firmware = { id: number; name: string; model: string; version: string; filename: string; size: number; sha256: string; created_at: string };
export const loadFirmware = () => api<{ firmware: Firmware[] }>('/firmware');
export const megabytes = (n: number) => (n / 1048576).toFixed(n < 1048576 ? 2 : 1) + ' MB';

export default function FirmwarePage() {
  const { data, error, reload } = useLoad(loadFirmware, []);
  const ask = useAsk();
  const file = useRef<HTMLInputElement>(null);
  const [form, setForm] = useState({ name: '', model: '', version: '' });
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<{ text: string; tone: string } | null>(null);
  const set = (key: keyof typeof form) => (e: { target: { value: string } }) => setForm({ ...form, [key]: e.target.value });
  const upload = async (e: FormEvent) => {
    e.preventDefault();
    const picked = file.current?.files?.[0];
    if (!picked) return;
    setBusy(true); setNote(null);
    try {
      const query = new URLSearchParams({ ...form, filename: picked.name.replace(/[^A-Za-z0-9._-]/g, '_').replace(/^\.+/, '') });
      const res = await fetch('/api/v1/firmware/upload?' + query, { method: 'POST', headers: { Authorization: 'Bearer ' + getToken() }, body: picked });
      if (!res.ok) throw new Error((await res.json().catch(() => null))?.error || 'HTTP ' + res.status);
      setForm({ name: '', model: '', version: '' });
      if (file.current) file.current.value = '';
      setNote({ text: 'Firmware tersimpan', tone: 'ok' }); reload();
    } catch (err) { setNote({ text: (err as Error).message, tone: 'bad' }); }
    setBusy(false);
  };
  const remove = async (f: Firmware) => {
    if (!await ask({ title: `Hapus ${f.name}?`, text: 'Modem yang belum selesai mengunduh akan gagal.', ok: 'Hapus', danger: true })) return;
    try { await api('/firmware/' + f.id, { method: 'DELETE' }); setNote(null); reload(); } catch (err) { setNote({ text: (err as Error).message, tone: 'bad' }); }
  };
  return (
    <>
      <PageHead title="Firmware" sub="Berkas yang diunduh modem dari server ini" />
      <Card title="Unggah">
        <form className="formrow" onSubmit={upload}>
          <Field label="Nama"><input required maxLength={120} value={form.name} onChange={set('name')} /></Field>
          <Field label="Model (product class)"><input required maxLength={64} value={form.model} onChange={set('model')} /></Field>
          <Field label="Versi"><input maxLength={64} value={form.version} onChange={set('version')} /></Field>
          <Field label="Berkas (maks 256 MB)"><input type="file" required ref={file} /></Field>
          <button type="submit" className="btn primary" disabled={busy}>{busy ? 'Mengunggah…' : 'Unggah'}</button>
        </form>
        <p className="muted">Model harus sama persis dengan product class modem. Firmware tidak akan dikirim ke model lain.</p>
        {note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
      </Card>
      <Card title="Tersimpan">
        {!data ? <Loading error={error} /> : !data.firmware.length ? <Empty>Belum ada firmware.</Empty> : data.firmware.map((f) => (
          <div className="row" key={f.id}>
            <div>
              <strong>{f.name}</strong> <span className="muted">{[f.model, f.version].filter(Boolean).join(', versi ')}</span>
              <div className="muted mono">{f.filename}, {megabytes(f.size)}, <Time value={f.created_at} /></div>
              <div className="muted mono" title="SHA-256">{f.sha256.slice(0, 16)}</div>
            </div>
            <button type="button" className="btn icon" aria-label={'Hapus ' + f.name} onClick={() => remove(f)}><Trash2 size={16} /></button>
          </div>
        ))}
      </Card>
    </>
  );
}

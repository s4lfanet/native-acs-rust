import { useState, type FormEvent } from 'react';
import { api, useLoad } from '../api';
import { Card, Field, useAsk } from '../ui';
import { loadFirmware } from '../pages/Firmware';

const WORD = 'FACTORY RESET';

export default function Maintenance({ deviceKey, model, onQueued }: { deviceKey: string; model: string; onQueued: () => void }) {
  const { data } = useLoad(loadFirmware, [deviceKey]);
  const ask = useAsk();
  const [fw, setFw] = useState('');
  const [word, setWord] = useState('');
  const [note, setNote] = useState<{ text: string; tone: string } | null>(null);
  const match = data?.firmware.filter((f) => f.model.toLowerCase() === model.toLowerCase()) ?? [];
  const send = async (path: string, body: unknown, done: string) => {
    try {
      const res = await api<{ queued?: number }>(path, { method: 'POST', body });
      setNote(res.queued === 0 ? { text: 'Tidak dikirim: masih ada tugas firmware yang belum selesai', tone: 'bad' } : { text: done, tone: 'ok' });
      onQueued();
    } catch (e) { setNote({ text: (e as Error).message, tone: 'bad' }); }
  };
  const upgrade = async (e: FormEvent) => {
    e.preventDefault();
    if (!await ask({ title: 'Pasang firmware?', text: 'Modem akan restart. Jangan matikan modem selama proses.', ok: 'Pasang', danger: true })) return;
    send('/bulk', { action: 'firmware', firmware_id: Number(fw), filter: { devices: [deviceKey] }, expect: 1 }, 'Firmware masuk antrean; pantau di Operasi massal');
  };
  const reset = (e: FormEvent) => {
    e.preventDefault();
    setWord('');
    send(`/devices/${encodeURIComponent(deviceKey)}/factory-reset`, { confirm: word }, 'Factory reset masuk antrean');
  };
  return (
    <Card title="Pemeliharaan">
      {match.length ? (
        <form className="formrow" onSubmit={upgrade}>
          <Field label="Firmware"><select required value={fw} onChange={(e) => setFw(e.target.value)}><option value="">Pilih…</option>{match.map((f) => <option key={f.id} value={f.id}>{f.name} {f.version}</option>)}</select></Field>
          <button type="submit" className="btn">Pasang firmware</button>
        </form>
      ) : <p className="muted">Belum ada firmware untuk model {model || 'ini'}.</p>}
      <form className="formrow divided" onSubmit={reset}>
        <Field label={`Ketik ${WORD} untuk menghapus seluruh konfigurasi modem (termasuk PPPoE dan WiFi)`}><input value={word} autoComplete="off" onChange={(e) => setWord(e.target.value)} /></Field>
        <button type="submit" className="btn danger" disabled={word !== WORD}>Factory reset</button>
      </form>
      {note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
    </Card>
  );
}

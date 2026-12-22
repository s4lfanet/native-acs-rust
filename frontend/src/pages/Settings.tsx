import { useState, type FormEvent } from 'react';
import { api, useLoad } from '../api';
import { Card, Field, Loading, PageHead, useMe } from '../ui';
import Nbi from '../settings/Nbi';
import Virtual from '../settings/Virtual';
import Import from '../settings/Import';

type Settings = { acs_url: string; autorefresh_hours: number; cwmp_user: string | null; connreq_user: string | null; secret_encryption: boolean; nbi_enabled: boolean };

export default function SettingsPage() {
  const { data, error, reload } = useLoad(() => api<Settings>('/settings'), []);
  return (
    <>
      <PageHead title="Pengaturan" sub="Berlaku untuk seluruh modem di server ini" />
      {!data ? <Loading error={error} /> : <Form data={data} saved={reload} />}
    </>
  );
}

function Form({ data, saved }: { data: Settings; saved: () => void }) {
  const admin = useMe().role === 'admin';
  const [url, setUrl] = useState(data.acs_url);
  const [hours, setHours] = useState(String(data.autorefresh_hours));
  const [note, setNote] = useState<{ text: string; tone: string } | null>(null);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    try {
      await api('/settings', { method: 'PUT', body: { acs_url: url.trim(), autorefresh_hours: Number(hours) } });
      setNote({ text: 'Pengaturan disimpan', tone: 'ok' });
      saved();
    } catch (err) { setNote({ text: (err as Error).message, tone: 'bad' }); }
  };
  return (
    <>
      <Card title="ACS">
        <form className="formrow" onSubmit={submit}>
          <Field label="URL ACS untuk modem"><input className="mono" disabled={!admin} placeholder="alamat server, port 7547" value={url} onChange={(e) => setUrl(e.target.value)} /></Field>
          <Field label="Ambil parameter otomatis tiap (jam, 0 = mati)"><input type="number" min={0} max={168} required disabled={!admin} value={hours} onChange={(e) => setHours(e.target.value)} /></Field>
          {admin && <button type="submit" className="btn primary">Simpan</button>}
        </form>
        <p className="muted">URL ACS dipakai aturan provision sebagai <code>{'{acs_url}'}</code>. Selama kosong, aturan yang membutuhkannya tidak menulis alamat ACS ke modem.</p>
        {note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
      </Card>
      {admin && <Nbi enabled={data.nbi_enabled} changed={saved} />}
      {admin && <Virtual />}
      {admin && <Import />}
      <Card title="Dari konfigurasi server">
        <dl className="kv">
          <dt>Akun CWMP (modem ke ACS)</dt><dd>{data.cwmp_user || 'tidak diatur'}</dd>
          <dt>Akun Connection Request</dt><dd>{data.connreq_user || 'tidak diatur'}</dd>
          <dt>Enkripsi nilai rahasia</dt><dd>{data.secret_encryption ? 'aktif' : 'belum ada kunci'}</dd>
        </dl>
      </Card>
    </>
  );
}

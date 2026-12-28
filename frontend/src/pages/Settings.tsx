import { useEffect, useState, type FormEvent } from 'react';
import { api, useLoad } from '../api';
import { Card, Field, Loading, PageHead, useMe } from '../ui';
import Nbi from '../settings/Nbi';
import Virtual from '../settings/Virtual';
import Import from '../settings/Import';
import Cwmp from '../settings/Cwmp';
import Branding from '../settings/Branding';

type Settings = { acs_url: string; autorefresh_hours: number; cwmp_user: string | null; cwmp_enabled: boolean; connreq_user: string | null; connreq_behind_nat: boolean; secret_encryption: boolean; nbi_enabled: boolean; nbi_revealable: boolean };

export default function SettingsPage() {
  const { data, error, reload } = useLoad(() => api<Settings>('/settings'), []);
  return (
    <>
      <PageHead title="Pengaturan" sub="Berlaku untuk seluruh modem di server ini" />
      {!data ? <Loading error={error} retry={reload} /> : <Form data={data} saved={reload} />}
    </>
  );
}

function Form({ data, saved }: { data: Settings; saved: () => void }) {
  const admin = useMe().role === 'admin';
  const [url, setUrl] = useState(data.acs_url);
  const [hours, setHours] = useState(String(data.autorefresh_hours));
  const [note, setNote] = useState<{ text: string; tone: string } | null>(null);
  const dirty = url.trim() !== data.acs_url || hours !== String(data.autorefresh_hours);
  useEffect(() => {
    if (!dirty) return;
    const warn = (e: BeforeUnloadEvent) => e.preventDefault();
    addEventListener('beforeunload', warn);
    return () => removeEventListener('beforeunload', warn);
  }, [dirty]);
  const sections: [string, string][] = [...(admin ? [['identitas', 'Identitas']] as [string, string][] : []), ['acs', 'ACS'], ...(admin && data.cwmp_enabled ? [['cwmp', 'Akun modem']] as [string, string][] : []), ...(admin ? [['nbi', 'NBI'], ['virtual', 'Parameter virtual'], ['impor', 'Impor GenieACS']] as [string, string][] : []), ['server', 'Server']];
  const setNat = async (on: boolean) => {
    try {
      await api('/settings', { method: 'PUT', body: { connreq_behind_nat: on } });
      setNote({ text: 'Pengaturan disimpan', tone: 'ok' });
      saved();
    } catch (err) { setNote({ text: (err as Error).message, tone: 'bad' }); }
  };
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    try {
      await api('/settings', { method: 'PUT', body: { acs_url: url.trim(), autorefresh_hours: Number(hours) } });
      setUrl(url.trim());
      setNote({ text: 'Pengaturan disimpan', tone: 'ok' });
      saved();
    } catch (err) { setNote({ text: (err as Error).message, tone: 'bad' }); }
  };
  return (
    <div className="settings">
      <nav aria-label="Bagian pengaturan">
        {sections.map(([id, label]) => <button type="button" key={id} onClick={() => document.getElementById('set-' + id)?.scrollIntoView({ behavior: 'smooth' })}>{label}</button>)}
      </nav>
      <div className="stack">
        {admin && <section id="set-identitas"><Branding /></section>}
        <section id="set-acs">
          <Card title="ACS">
            <form className="formrow" onSubmit={submit}>
              <Field label="URL ACS untuk modem"><input className="mono" disabled={!admin} placeholder="alamat server, port 7547" value={url} onChange={(e) => setUrl(e.target.value)} /></Field>
              <Field label="Ambil parameter otomatis tiap (jam, 0 = mati)"><input type="number" min={0} max={168} required disabled={!admin} value={hours} onChange={(e) => setHours(e.target.value)} /></Field>
              {admin && <button type="submit" className="btn primary" disabled={!dirty}>Simpan</button>}
            </form>
            <p className="muted">URL ACS dipakai aturan provision sebagai <code>{'{acs_url}'}</code>. Selama kosong, aturan yang membutuhkannya tidak menulis alamat ACS ke modem.</p>
            <label><input type="checkbox" disabled={!admin} checked={data.connreq_behind_nat} onChange={(e) => setNat(e.target.checked)} /> Modem sampai ke ACS lewat NAT</label>
            <p className="muted">Nyalakan bila semua modem terbaca dengan IP router. ACS lalu memanggil modem di IP TR-069 yang dilaporkannya (hanya jaringan privat). Server ACS harus punya rute ke IP itu.</p>
            {dirty && <p className="msg warn" role="status">Ada perubahan yang belum disimpan.</p>}
            {!dirty && note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
          </Card>
        </section>
        {admin && data.cwmp_enabled && <section id="set-cwmp"><Cwmp user={data.cwmp_user} changed={saved} /></section>}
        {admin && <section id="set-nbi"><Nbi enabled={data.nbi_enabled} revealable={data.nbi_revealable} changed={saved} /></section>}
        {admin && <section id="set-virtual"><Virtual /></section>}
        {admin && <section id="set-impor"><Import /></section>}
        <section id="set-server">
          <Card title="Informasi server">
            <dl className="kv">
              <dt>Akun CWMP (modem ke ACS)</dt><dd>{data.cwmp_user || 'tidak diatur'}</dd>
              <dt>Akun Connection Request</dt><dd>{data.connreq_user || 'tidak diatur'}</dd>
              <dt>Enkripsi nilai rahasia</dt><dd>{data.secret_encryption ? 'aktif' : 'belum ada kunci'}</dd>
            </dl>
          </Card>
        </section>
      </div>
    </div>
  );
}

import { useState, type FormEvent } from 'react';
import { api, useLoad } from '../api';
import { Badge, Card, Field, Time, useAsk } from '../ui';

type Run = { id: number; kind: string; status: string; note: string; created_at: string };
const KIND = new Map([['nokia_pppoe', 'WAN PPPoE (Nokia)'], ['fh_acl_rules', 'Aturan ACL FiberHome'], ['zte_http_wan', 'Web modem dari WAN (ZTE)'], ['web_wan_open', 'Buka web modem dari WAN'], ['web_wan_close', 'Tutup web modem dari WAN'], ['port_forward', 'Port forwarding'], ['add_wan', 'Tambah WAN']]);
const STATE = new Map([['running', ['running', 'Berjalan']], ['done', ['completed', 'Selesai']], ['failed', ['failed', 'Gagal']]]);

/** Jenis yang cocok dengan produsen modem. */
function kindsFor(manufacturer: string) {
  const m = manufacturer.toUpperCase();
  if (m === 'ALCL') return ['nokia_pppoe'];
  if (m === 'ZTE') return ['web_wan_open', 'web_wan_close'];
  return m.includes('FIBERHOME') || m.startsWith('FH') ? ['fh_acl_rules', 'web_wan_open', 'web_wan_close'] : [];
}

export default function Workflows({ deviceKey, manufacturer, canEdit }: { deviceKey: string; manufacturer: string; canEdit: boolean }) {
  const path = `/devices/${encodeURIComponent(deviceKey)}/workflows`;
  const { data, reload } = useLoad(() => api<{ workflows: Run[] }>(path), [deviceKey], true);
  const kinds = kindsFor(manufacturer);
  const ask = useAsk();
  const [vlan, setVlan] = useState('');
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  if (!data || (!kinds.length && !data.workflows.length)) return null;
  const start = async (kind: string) => {
    const remote = kind !== 'nokia_pppoe' && kind !== 'web_wan_close';
    const text = kind === 'web_wan_close' ? 'Halaman web modem ditutup dari sisi WAN. Bila aturan otomatis "akses web remote" aktif, aksesnya akan dibuka lagi.'
      : remote ? 'Halaman web modem akan bisa dijangkau dari sisi WAN.' : 'Modem akan dibuatkan koneksi WAN PPPoE.';
    if (!await ask({ title: `Jalankan ${KIND.get(kind)}?`, text, ok: 'Jalankan', danger: remote })) return;
    try {
      await api(path, { method: 'POST', body: kind === 'nokia_pppoe' ? { kind, vlan: Number(vlan), username, password: password || null } : { kind } });
      setError(''); setPassword(''); reload();
    } catch (e) { setError((e as Error).message); }
  };
  const pppoe = (e: FormEvent) => { e.preventDefault(); start('nokia_pppoe'); };
  return (
    <Card title="Workflow">
      {canEdit && kinds.map((k) => (k === 'nokia_pppoe' ? (
        <form className="formrow" key={k} onSubmit={pppoe}>
          <Field label="VLAN"><input type="number" min={1} max={4094} required value={vlan} onChange={(e) => setVlan(e.target.value)} /></Field>
          <Field label="Nama pengguna PPPoE"><input required maxLength={64} value={username} onChange={(e) => setUsername(e.target.value)} /></Field>
          <Field label="Kata sandi PPPoE"><input type="password" autoComplete="new-password" maxLength={64} value={password} onChange={(e) => setPassword(e.target.value)} /></Field>
          <button type="submit" className="btn">Buat WAN PPPoE</button>
        </form>
      ) : <div className="actions" key={k}><button type="button" className="btn" onClick={() => start(k)}>{KIND.get(k)}</button></div>))}
      {error && <p className="msg bad" role="alert">{error}</p>}
      {data.workflows.map((w) => {
        const [tone, label] = STATE.get(w.status) ?? ['', w.status];
        return <p className="run" key={w.id}><Badge kind={tone}>{label}</Badge> <strong>{KIND.get(w.kind) ?? w.kind}</strong> <span className="muted">{w.note} <Time value={w.created_at} /></span></p>;
      })}
    </Card>
  );
}

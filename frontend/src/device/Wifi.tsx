import { useState, type FormEvent } from 'react';
import { Card, Field, useAsk } from '../ui';
import type { StateItem } from '../types';

const BANDS = [['wifi.ssid_24', '2,4 GHz'], ['wifi.ssid_5', '5 GHz']];
/** Path kata sandi hanya dipakai bila memang dilaporkan modem; tidak ditebak. */
const KEYS = ['PreSharedKey.1.KeyPassphrase', 'KeyPassphrase'];
type Params = { name: string; value: string; xsd_type: string }[];

export default function Wifi({ state, secretPaths, encryption, onSend }: { state: StateItem[]; secretPaths: string[]; encryption: boolean; onSend: (params: Params) => void }) {
  const bands = BANDS.flatMap(([domain, label]) => {
    const s = state.find((x) => x.domain === domain);
    if (!s?.raw_path.endsWith('.SSID')) return [];
    const prefix = s.raw_path.slice(0, -4);
    return [{ label, path: s.raw_path, current: s.raw_value, pass: KEYS.map((k) => prefix + k).find((p) => secretPaths.includes(p)) }];
  });
  const [index, setIndex] = useState(0);
  const [ssid, setSsid] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  const ask = useAsk();
  if (!bands.length) return null;
  const band = bands[index] || bands[0];
  const canPass = !!band.pass && encryption;
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const name = ssid.trim(), pass = canPass ? password : '';
    if (!name && !pass) return setError('Isi nama WiFi baru atau kata sandi baru.');
    if (new TextEncoder().encode(name).length > 32) return setError('Nama WiFi maksimal 32 karakter.');
    if (pass && (pass.length < 8 || pass.length > 63)) return setError('Kata sandi WiFi harus 8–63 karakter.');
    setError('');
    if (!await ask({ title: `Ubah WiFi ${band.label}?`, text: 'Perangkat pelanggan yang tersambung akan terputus dan harus menyambung ulang.', ok: 'Ubah WiFi' })) return;
    const params: Params = [];
    if (name) params.push({ name: band.path, value: name, xsd_type: 'string' });
    if (pass) params.push({ name: band.pass!, value: pass, xsd_type: 'string' });
    onSend(params);
    setSsid(''); setPassword('');
  };
  return (
    <Card title="Ganti WiFi">
      <form className="formrow" onSubmit={submit}>
        <Field label="Pita"><select value={index} onChange={(e) => { setIndex(Number(e.target.value)); setSsid(''); setPassword(''); }}>{bands.map((b, i) => <option key={b.path} value={i}>{b.label}</option>)}</select></Field>
        <Field label="Nama WiFi baru"><input value={ssid} placeholder={band.current} onChange={(e) => setSsid(e.target.value)} /></Field>
        <Field label="Kata sandi baru"><input type="password" autoComplete="new-password" disabled={!canPass} value={password} placeholder="Kosongkan bila tetap" onChange={(e) => setPassword(e.target.value)} /></Field>
        <button type="submit" className="btn">Ubah WiFi</button>
      </form>
      {!band.pass && <p className="muted">Kata sandi belum bisa diubah: modem belum melaporkan parameternya. Coba “Segarkan parameter”.</p>}
      {band.pass && !encryption && <p className="muted">Kata sandi belum bisa diubah: kunci enkripsi (CREDENTIAL_ENCRYPTION_KEY) belum diatur di server.</p>}
      {error && <p className="msg bad" role="alert">{error}</p>}
    </Card>
  );
}

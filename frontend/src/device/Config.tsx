import { useState, type FormEvent } from 'react';
import { api, useLoad } from '../api';
import { Card, Empty, Field, Loading, useAsk } from '../ui';
import { Tabs } from '../components/Tabs';

type ConfigField = { name: string; label: string; value: string; kind: 'bool' | 'number' | 'text'; secret: boolean; editable: boolean; options: string[] };
type Section = { section: string; base: string; title: string | null; fields: ConfigField[] };
type Host = { name: string; ip: string; mac: string; iface: string; active: boolean };
type Client = { wifi: string; ssid: string; mac: string; ip: string; signal: string };

const TABS: [string, string][] = [['wifi', 'WiFi'], ['wan', 'WAN'], ['lan', 'LAN'], ['admin', 'Admin web'], ['mgmt', 'Manajemen'], ['hosts', 'Klien LAN']];
const LABELS = new Map([['SSID', 'Nama WiFi'], ['KeyPassphrase', 'Kunci WiFi'], ['PreSharedKey', 'Kunci PSK'], ['Enable', 'Aktif'], ['Channel', 'Kanal'], ['SSIDAdvertisementEnabled', 'Siarkan nama'], ['Username', 'Nama pengguna'], ['Password', 'Kata sandi'], ['VLANID', 'VLAN ID'], ['TotalAssociations', 'Klien tersambung'], ['BeaconType', 'Keamanan'], ['ModeEnabled', 'Keamanan'], ['IEEE11iEncryptionModes', 'Enkripsi WPA2'], ['WPAEncryptionModes', 'Enkripsi WPA'], ['AutoChannelEnable', 'Kanal otomatis'], ['TransmitPower', 'Daya pancar (%)'], ['Standard', 'Standar'], ['OperatingFrequencyBand', 'Band']]);
const OPTION_LABELS = new Map([['None', 'Terbuka (tanpa kata sandi)'], ['Basic', 'Basic / WEP'], ['11i', 'WPA2'], ['WPAand11i', 'WPA + WPA2'], ['AESEncryption', 'AES'], ['TKIPEncryption', 'TKIP'], ['TKIPandAESEncryption', 'TKIP + AES']]);

const isOn = (v: string) => v === '1' || v.toLowerCase() === 'true';

export default function Config({ deviceKey, canEdit, onQueued }: { deviceKey: string; canEdit: boolean; onQueued: () => void }) {
  const path = `/devices/${encodeURIComponent(deviceKey)}/config`;
  const { data, error, reload } = useLoad(() => api<{ sections: Section[]; hosts: Host[]; wifi_clients: Client[] }>(path), [deviceKey]);
  const [tab, setTab] = useState('');
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [note, setNote] = useState<{ text: string; tone: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const ask = useAsk();
  if (!data) return <Card title="Konfigurasi"><Loading error={error} /></Card>;

  // VLAN di tingkat WANConnectionDevice ditampilkan bersama WAN.
  const group = (s: Section) => (s.section === 'wanlink' ? 'wan' : s.section);
  const tabs = TABS.filter(([k]) => (k === 'hosts' ? data.hosts.length : data.sections.some((s) => group(s) === k)));
  const current = tabs.some(([k]) => k === tab) ? tab : tabs[0]?.[0];
  const changes = Object.entries(edits);

  const set = (f: ConfigField, v: string) => setEdits((old) => {
    const next = { ...old };
    if (v === (f.secret ? '' : f.value)) delete next[f.name];
    else next[f.name] = v;
    return next;
  });
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const opens = changes.some(([name, value]) => /\.(BeaconType|ModeEnabled)$/.test(name) && value === 'None');
    const text = (opens ? 'WiFi akan TERBUKA: siapa pun bisa tersambung tanpa kata sandi. ' : '') + 'Perubahan WiFi atau WAN dapat memutus pelanggan sebentar.';
    if (!await ask({ title: `Kirim ${changes.length} perubahan ke modem?`, text, ok: 'Kirim', danger: opens })) return;
    setBusy(true);
    try {
      const r = await api<{ task_id: number }>(path, { method: 'POST', body: { changes: changes.map(([name, value]) => ({ name, value })) } });
      setNote({ text: `Perubahan dijadwalkan (tugas #${r.task_id}). Dijalankan saat modem terhubung.`, tone: 'ok' });
      setEdits({});
      onQueued();
      reload();
    } catch (err) {
      setNote({ text: (err as Error).message, tone: 'bad' });
    }
    setBusy(false);
  };

  const input = (f: ConfigField) => {
    const value = edits[f.name] ?? f.value;
    const off = !canEdit || !f.editable;
    if (f.options.length && !f.secret) {
      const options = f.options.includes(f.value) ? f.options : [f.value, ...f.options];
      return <select disabled={off} value={value} onChange={(e) => set(f, e.target.value)}>{options.map((o) => <option key={o} value={o}>{OPTION_LABELS.get(o) ?? (o || '-')}</option>)}</select>;
    }
    if (f.kind === 'bool' && !f.secret) {
      return <select disabled={off} value={isOn(value) ? '1' : '0'} onChange={(e) => set(f, (e.target.value === '1') === isOn(f.value) ? f.value : e.target.value)}><option value="1">Ya</option><option value="0">Tidak</option></select>;
    }
    return <input type={f.secret ? 'password' : 'text'} inputMode={f.kind === 'number' ? 'numeric' : undefined} autoComplete={f.secret ? 'new-password' : 'off'} disabled={off}
      placeholder={f.secret ? 'Kosongkan bila tetap' : undefined} value={value} onChange={(e) => set(f, e.target.value)} />;
  };

  return (
    <Card title="Konfigurasi">
      {!tabs.length ? <Empty>Modem belum melaporkan parameter konfigurasi. Jalankan “Segarkan parameter” dulu.</Empty> : (
        <form onSubmit={submit}>
          <Tabs tabs={tabs} current={current!} onChange={setTab} label="Bagian konfigurasi" idBase="cfg" />
          {current === 'hosts' ? (
            <table className="table">
              <thead><tr><th>Nama</th><th>IP</th><th>MAC</th><th>Antarmuka</th><th>Aktif</th></tr></thead>
              <tbody>{data.hosts.map((h) => (
                <tr key={h.mac + h.ip}><td data-label="Nama">{h.name || '-'}</td><td data-label="IP" className="mono">{h.ip || '-'}</td><td data-label="MAC" className="mono">{h.mac || '-'}</td><td data-label="Antarmuka">{h.iface || '-'}</td><td data-label="Aktif">{h.active ? 'Ya' : 'Tidak'}</td></tr>
              ))}</tbody>
            </table>
          ) : data.sections.filter((s) => group(s) === current).map((s) => (
            <fieldset key={s.base} className="cfg">
              <legend className={s.title ? '' : 'mono'}>{s.title ?? s.base.replace(/^(InternetGatewayDevice|Device)\./, '')}</legend>
              <div className="fields">{s.fields.map((f) => <Field key={f.name} label={LABELS.get(f.label) ?? f.label}>{input(f)}</Field>)}</div>
            </fieldset>
          ))}
          {current === 'wifi' && data.wifi_clients.length > 0 && (
            <table className="table">
              <thead><tr><th>Perangkat WiFi (MAC)</th><th>SSID</th><th>IP</th><th>Sinyal</th></tr></thead>
              <tbody>{data.wifi_clients.map((c) => (
                <tr key={c.wifi + c.mac}><td data-label="MAC" className="mono">{c.mac}</td><td data-label="SSID">{c.ssid || 'WiFi ' + c.wifi}</td><td data-label="IP" className="mono">{c.ip || '-'}</td><td data-label="Sinyal">{c.signal || '-'}</td></tr>
              ))}</tbody>
            </table>
          )}
          {canEdit && current !== 'hosts' && (
            <div className="actions save">
              <button type="submit" className="btn primary" disabled={busy || !changes.length}>Kirim {changes.length || ''} perubahan</button>
              {changes.length > 0 && <button type="button" className="btn" onClick={() => setEdits({})}>Batalkan</button>}
            </div>
          )}
          {note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
        </form>
      )}
    </Card>
  );
}

import { useState, type FormEvent } from 'react';
import { Plus, Trash2 } from 'lucide-react';
import { api, useLoad } from '../api';
import { Badge, Card, Empty, Field, useAsk } from '../ui';

type Wan = { object: string; name: string; kind: string; connection_type: string; vlan: string; tag: '' | 'tag' | 'untag'; priority: string; nat: boolean | null; ip_mode: string; bind: string[]; service: string; status: string; ip: string; enabled: boolean; locked: string };
type Support = { priority: boolean; ip_mode: boolean; bind: boolean; service: boolean };
type Data = { can_add: boolean; wans: Wan[]; ports: { id: string; label: string }[]; services: string[]; support: Support };
const MODES = new Map([['pppoe', 'PPPoE (route)'], ['dhcp', 'IP DHCP (route)'], ['static', 'IP statis (route)'], ['bridge', 'Bridge PPPoE'], ['bridge_ip', 'Bridge IP']]);
const SERVICE = new Map([['INTERNET', 'Internet'], ['IPTV', 'IPTV'], ['VOIP', 'VoIP'], ['OTHER', 'Lainnya']]);
const EMPTY = { mode: 'pppoe', tag: 'tag', vlan: '', username: '', password: '', service: 'INTERNET', nat: '1', priority: '', ip_mode: '', mtu: '', ip: '', mask: '', gateway: '', dns: '' };
type Form = typeof EMPTY;
type Note = { text: string; tone: string } | null;

const facts = (w: Wan) => [
  ['Tipe', [w.kind, w.connection_type].filter(Boolean).join(', ')],
  ['VLAN', w.tag === 'untag' ? 'tanpa tag' : w.vlan ? w.vlan + (w.tag === 'tag' ? ' (tag)' : '') : ''],
  ['Prioritas 802.1p', w.tag === 'untag' ? '' : w.priority], ['Layanan', w.service], ['NAT', w.nat === null ? '' : w.nat ? 'aktif' : 'mati'],
  ['Mode IP', w.ip_mode], ['Alamat IP', w.ip], ['Terikat ke', w.bind.join(', ')],
].filter(([, v]) => v);

export default function WanList({ deviceKey, canEdit, onQueued }: { deviceKey: string; canEdit: boolean; onQueued: () => void }) {
  const path = `/devices/${encodeURIComponent(deviceKey)}/wans`;
  const { data, reload } = useLoad(() => api<Data>(path), [deviceKey], true);
  const ask = useAsk();
  const [adding, setAdding] = useState(false);
  const [note, setNote] = useState<Note>(null);
  if (!data || (!data.wans.length && !data.can_add)) return null;
  const send = async (url: string, body: unknown, done: string) => {
    try {
      await api(url, { method: 'POST', body });
      setNote({ text: done, tone: 'ok' }); reload(); onQueued();
      return true;
    } catch (e) { setNote({ text: (e as Error).message, tone: 'bad' }); return false; }
  };
  const remove = async (w: Wan) => {
    if (!await ask({ title: `Hapus ${w.name || w.kind}?`, text: 'Layanan pelanggan di WAN ini terputus dan pengaturannya hilang. Tidak bisa dibatalkan.', ok: 'Hapus WAN', danger: true })) return;
    send(path + '/delete', { object: w.object }, 'Penghapusan masuk antrean');
  };
  return (
    <Card title="Koneksi WAN" aside={canEdit && data.can_add && !adding && <button type="button" className="btn small" onClick={() => { setAdding(true); setNote(null); }}><Plus size={14} aria-hidden="true" />Tambah WAN</button>}>
      {data.wans.map((w) => (
        <div className="row" key={w.object}>
          <div className="grow">
            <p className="list-title"><strong>{w.name || `${w.kind} tanpa nama`}</strong>{w.status && <Badge kind={w.status === 'Connected' ? 'active' : 'stale'}>{w.status}</Badge>}{!w.enabled && <Badge kind="">nonaktif</Badge>}</p>
            <dl className="facts tight">{facts(w).map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
            {canEdit && w.locked && <p className="muted">Tidak bisa dihapus: {w.locked}.</p>}
          </div>
          {canEdit && !w.locked && <button type="button" className="btn icon" aria-label={`Hapus WAN ${w.name}`} onClick={() => remove(w)}><Trash2 size={16} /></button>}
        </div>
      ))}
      {!data.wans.length && <Empty>Belum ada koneksi WAN.</Empty>}
      {adding && <AddWan data={data} close={() => setAdding(false)} send={(body) => send(path, body, 'WAN sedang dibuat; hasil akhirnya ada di tab Otomasi')} />}
      {note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
    </Card>
  );
}

function AddWan({ data, close, send }: { data: Data; close: () => void; send: (body: unknown) => Promise<boolean> }) {
  const ask = useAsk();
  const [form, setForm] = useState<Form>(EMPTY);
  const [bind, setBind] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const set = (key: keyof Form) => (e: { target: { value: string } }) => setForm({ ...form, [key]: e.target.value });
  const tagged = form.tag === 'tag', routed = !form.mode.startsWith('bridge');
  const doubtful = [!data.support.priority && 'prioritas', !data.support.ip_mode && 'mode IP', !data.support.bind && 'ikatan port'].filter(Boolean).join(', ');
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const tag = tagged ? 'VLAN ' + form.vlan : 'tanpa tag VLAN';
    if (!await ask({ title: `Tambah WAN ${MODES.get(form.mode)}, ${tag}?`, text: 'Konfigurasi modem sungguhan akan diubah.' + (bind.length ? ' Port yang diikat akan pindah dari WAN lamanya.' : ''), ok: 'Tambah WAN' })) return;
    setBusy(true);
    const only = (when: boolean, v: string) => (when ? v.trim() : '');
    const ok = await send({
      mode: form.mode, untagged: !tagged, vlan: tagged ? Number(form.vlan) : 0, username: only(form.mode === 'pppoe', form.username), password: form.mode === 'pppoe' ? form.password : '',
      service: form.service, no_nat: routed && form.nat === '0', priority: tagged && form.priority ? Number(form.priority) : null, ip_mode: only(routed, form.ip_mode), mtu: form.mtu ? Number(form.mtu) : null, bind,
      ...(form.mode === 'static' && { ip: form.ip.trim(), mask: form.mask.trim(), gateway: form.gateway.trim(), dns: form.dns.trim() }),
    });
    setBusy(false);
    if (ok) close();
  };
  return (
    <form className="editor" onSubmit={submit} aria-label="Tambah WAN">
      <section className="group">
        <header><h3>Koneksi</h3><p>Samakan VLAN dengan service-port di OLT.</p></header>
        <div className="fields">
          <Field label="Tipe koneksi"><select value={form.mode} onChange={set('mode')}>{[...MODES].map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select></Field>
          <Field label="Tag VLAN"><select value={form.tag} onChange={set('tag')}><option value="tag">Tag</option><option value="untag">Tanpa tag (untag)</option></select></Field>
          {tagged && <Field label="VLAN ID"><input type="number" min={1} max={4094} required value={form.vlan} onChange={set('vlan')} /></Field>}
          {form.mode === 'pppoe' && <>
            <Field label="Nama pengguna PPPoE"><input required maxLength={64} autoComplete="off" value={form.username} onChange={set('username')} /></Field>
            <Field label="Kata sandi PPPoE"><input type="password" required maxLength={64} autoComplete="new-password" value={form.password} onChange={set('password')} /></Field>
          </>}
          {form.mode === 'static' && <>
            <Field label="Alamat IP"><input className="mono" required placeholder="10.10.1.2" value={form.ip} onChange={set('ip')} /></Field>
            <Field label="Subnet mask"><input className="mono" required placeholder="255.255.255.0" value={form.mask} onChange={set('mask')} /></Field>
            <Field label="Gateway"><input className="mono" required placeholder="10.10.1.1" value={form.gateway} onChange={set('gateway')} /></Field>
            <Field label="DNS (pisahkan koma)"><input className="mono" placeholder="8.8.8.8, 1.1.1.1" value={form.dns} onChange={set('dns')} /></Field>
          </>}
          <Field label="Layanan"><select value={form.service} onChange={set('service')}>{data.services.map((s) => <option key={s} value={s}>{SERVICE.get(s) ?? s}</option>)}</select></Field>
          {routed && <Field label="NAT"><select value={form.nat} onChange={set('nat')}><option value="1">Aktif</option><option value="0">Mati</option></select></Field>}
        </div>
      </section>
      {data.ports.length > 0 && (
        <section className="group">
          <header><h3>Ikat ke port</h3><p>Port LAN dan WiFi yang memakai WAN ini. Kosongkan bila tidak diatur.</p></header>
          <div className="checks flat">{data.ports.map((p) => <label key={p.id}><input type="checkbox" checked={bind.includes(p.id)} onChange={(e) => setBind(e.target.checked ? [...bind, p.id] : bind.filter((x) => x !== p.id))} />{p.label}</label>)}</div>
        </section>
      )}
      <section className="group">
        <header><h3>Lanjutan</h3><p>Boleh dikosongkan; modem memakai bawaannya.</p></header>
        <div className="fields">
          {tagged && <Field label="Prioritas 802.1p"><select value={form.priority} onChange={set('priority')}><option value="">Bawaan</option>{[0, 1, 2, 3, 4, 5, 6, 7].map((n) => <option key={n}>{n}</option>)}</select></Field>}
          {routed && <Field label="Mode IP"><select value={form.ip_mode} onChange={set('ip_mode')}><option value="">Bawaan</option><option value="ipv4">IPv4</option><option value="ipv6">IPv6</option><option value="dual">IPv4 dan IPv6</option></select></Field>}
          <Field label="MTU"><input type="number" min={576} max={1500} placeholder="bawaan" value={form.mtu} onChange={set('mtu')} /></Field>
        </div>
      </section>
      {doubtful && <p className="muted">WAN yang ada di modem ini tidak melaporkan {doubtful}. Bila diisi tetapi tidak didukung, bagian itu dilewati dan disebut di hasil akhir.</p>}
      <div className="actions save">
        <button type="submit" className="btn primary" disabled={busy}>Tambah WAN</button>
        <button type="button" className="btn" onClick={close}>Batal</button>
      </div>
    </form>
  );
}

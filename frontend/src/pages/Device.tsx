import { useCallback, useEffect, useRef, useState, type FormEvent, type ReactNode } from 'react';
import { Link, useNavigate, useParams, useSearchParams } from 'react-router-dom';
import { ArrowLeft, Plug, Power, RotateCw, Trash2 } from 'lucide-react';
import { api, exact, useLoad } from '../api';
import { Card, Empty, Field, Loading, PresenceBadge, presenceNote, Stale, Time, useAsk, useMe } from '../ui';
import { webUrl } from '../reading';
import { REMOVE_TEXT } from '../devices/remove';
import type { Device as DeviceT, Fault, Param, StateItem, Task } from '../types';
import { Copyable } from '../components/Copy';
import { Tabs } from '../components/Tabs';
import { ParamExplorer } from '../components/ParamExplorer';
import { devicesPath } from './Devices';
import Diagnostics from '../device/Diagnostics';
import Summary from '../device/Summary';
import Clients from '../device/Clients';
import Config from '../device/Config';
import Tags from '../device/Tags';
import Workflows from '../device/Workflows';
import Maintenance from '../device/Maintenance';
import PortForward from '../device/PortForward';
import WanList from '../device/Wan';
import { Delivery, type Wake } from '../device/Delivery';
import { TaskTable } from './Tasks';

const TYPES = ['string', 'unsignedInt', 'int', 'boolean'];

/* Info jaringan yang dibaca langsung dari parameter; baris tanpa data tidak ditampilkan. */
const NETWORK: [string, RegExp][] = [
  ['MAC WAN', /WAN(?:PPP|IP)Connection\.\d+\.MACAddress$/],
  ['VLAN', /WANDevice\..*(?:\.|_)VLANID(?:Mark)?$/i],
  ['Interval Inform (detik)', /ManagementServer\.PeriodicInformInterval$/],
  ['URL Connection Request', /ManagementServer\.ConnectionRequestURL$/],
];
const network = (params: Param[]) => NETWORK.flatMap(([label, re]) => {
  const values = [...new Set(params.filter((p) => re.test(p.path) && p.value && !['0', '-1', '00:00:00:00:00:00'].includes(p.value)).map((p) => p.value!))];
  return values.length ? [[label, values.join(', ')] as [string, string]] : [];
});
type Note = { text: string; tone: 'ok' | 'warn' | 'bad' } | null;

export default function Device() {
  const { key = '' } = useParams();
  const enc = encodeURIComponent(key);
  const { data, error, at, reload } = useLoad(() => Promise.all([
    api<DeviceT & { parameters: Param[]; secret_paths: string[] }>('/devices/' + enc), api<{ tasks: Task[]; wake?: Wake }>(`/tasks?limit=10&device_key=${enc}`),
    api<{ state: StateItem[] }>(`/devices/${enc}/state`), api<{ faults: Fault[] }>(`/faults?per_page=10&device_key=${enc}`),
  ]), [key]);
  const [search, setSearch] = useSearchParams();
  const ask = useAsk();
  const navigate = useNavigate();
  const role = useMe().role;
  const canOperate = role !== 'viewer';
  const [note, setNote] = useState<Note>(null);
  const [path, setPath] = useState('');
  const [value, setValue] = useState('');
  const [type, setType] = useState('string');
  const valueRef = useRef<HTMLInputElement>(null);
  // Identitas tetap agar polling diagnostik tidak diulang dari awal setiap render.
  const reloadRef = useRef(reload);
  reloadRef.current = reload;
  const refresh = useCallback(() => reloadRef.current(), []);
  const [focusValue, setFocusValue] = useState(0);
  useEffect(() => {
    if (!focusValue) return;
    valueRef.current?.scrollIntoView({ block: 'center' });
    valueRef.current?.focus();
  }, [focusValue]);
  if (!data) return <Loading error={error} retry={reload} />;
  const [d, { tasks, wake }, { state }, { faults }] = data;
  const root = d.data_model === 'tr181' ? 'Device.' : 'InternetGatewayDevice.';

  const run = async (fn: () => Promise<Note>) => {
    try { setNote(await fn()); reload(); } catch (e) { setNote({ text: (e as Error).message, tone: 'bad' }); }
  };
  const send = (request: object, done: string) => run(async () => {
    const t = await api<{ id?: number; task_id?: number }>('/tasks', { method: 'POST', body: { device_key: d.device_key, request, created_by: 'web', expires_in_secs: 3600 } });
    return { text: `${done} (tugas #${t.id || t.task_id})`, tone: 'ok' };
  });
  const connect = () => run(async () => {
    const r = await api<{ result?: string }>(`/devices/${d.id}/connection-request`, { method: 'POST', body: {} });
    return { text: 'Connection Request: ' + (r.result || 'terkirim'), tone: r.result === 'sent' ? 'ok' : 'warn' };
  });
  const clear = async () => {
    if (!await ask({ title: 'Batalkan semua tugas antre?', text: d.serial_number, ok: 'Batalkan tugas', danger: true })) return;
    run(async () => {
      const r = await api<{ cancelled: number }>(`/devices/${enc}/tasks/clear`, { method: 'POST', body: { by: 'web' } });
      return { text: r.cancelled + ' tugas antre dibatalkan', tone: 'ok' };
    });
  };
  const reboot = async () => {
    if (await ask({ title: 'Reboot modem?', text: `Layanan pelanggan ${d.serial_number} terputus sebentar.`, ok: 'Reboot', danger: true }))
      send({ rpc: 'Reboot', command_key: 'web-' + Date.now() }, 'Reboot dijadwalkan');
  };
  const remove = async () => {
    if (!await ask({ title: `Hapus ${d.serial_number} dari ACS?`, text: REMOVE_TEXT, ok: 'Hapus', danger: true })) return;
    try { await api('/devices/' + enc, { method: 'DELETE' }); navigate(devicesPath(), { replace: true }); } catch (e) { setNote({ text: (e as Error).message, tone: 'bad' }); }
  };
  const change = async (e: FormEvent) => {
    e.preventDefault();
    const name = path.trim();
    if (!name || name.endsWith('.')) return setNote({ text: 'Isi path parameter lengkap, tidak diakhiri titik', tone: 'warn' });
    if (await ask({ title: 'Ubah parameter di modem?', text: `${name} pada ${d.serial_number}. Perubahan dikirim ke modem sungguhan.`, ok: 'Ubah' }))
      send({ rpc: 'SetParameterValues', params: [{ name, value, xsd_type: type }], parameter_key: 'web-' + Date.now() }, 'Perubahan dijadwalkan');
  };
  const edit = (p: Param) => {
    setPath(p.path);
    setValue(p.value ?? '');
    const t = (p.type || '').replace('xsd:', '');
    if (TYPES.includes(t)) setType(t);
    setFocusValue((n) => n + 1);
  };

  const tabs: [string, string][] = [['ringkasan', 'Ringkasan'], ['konfigurasi', 'Konfigurasi'], ['parameter', 'Parameter'],
    ...(canOperate ? [['diagnostik', 'Diagnostik'] as [string, string]] : []), ['otomasi', 'Otomasi'], ['tugas', 'Tugas & gangguan'],
    ...(canOperate ? [['pemeliharaan', 'Pemeliharaan'] as [string, string]] : [])];
  const tab = tabs.find(([k]) => k === search.get('tab'))?.[0] ?? 'ringkasan';
  const panel = (name: string, children: ReactNode) => <div className="tabpanel" role="tabpanel" aria-labelledby={'dev-' + name} hidden={tab !== name}>{children}</div>;
  const ip = d.tr069_ip ?? d.last_ip;
  const webIp = webUrl(ip, d.manufacturer);
  const facts = [['Product class', d.product_class], ['OUI', d.oui], ['Hardware', d.hardware_version], ...network(d.parameters),
    ['Data model', d.data_model], ['Boot terakhir', exact(d.last_boot_at)], ['Pertama terlihat', exact(d.first_seen_at)], ['Jumlah Inform', d.inform_count]] as const;

  return (
    <>
      <Link to={devicesPath()} className="back"><ArrowLeft size={16} aria-hidden="true" />Perangkat</Link>
      <header className="devhead">
        <div className="devtop"><div>
          <h1><Copyable value={d.serial_number} what="serial"><span className="mono">{d.serial_number}</span></Copyable><PresenceBadge value={d.presence} /></h1>
          <Tags deviceKey={d.device_key} canEdit={canOperate} />
        </div>
        <div className="actions">
          {canOperate && <button type="button" className="btn primary" onClick={connect}><Plug size={16} aria-hidden="true" />Minta koneksi</button>}
          {canOperate && <button type="button" className="btn" onClick={() => send({ rpc: 'GetParameterValues', names: [root] }, 'Penyegaran dijadwalkan')}><RotateCw size={16} aria-hidden="true" />Segarkan parameter</button>}
        </div></div>
        <dl className="devmeta">
          <div><dt>Model</dt><dd>{[d.manufacturer, d.model_name].filter(Boolean).join(' ') || 'tidak dilaporkan'}</dd></div>
          <div><dt>Firmware</dt><dd className="mono">{d.software_version || '-'}</dd></div>
          <div><dt>Alamat IP</dt><dd className="mono">{ip ? <Copyable value={ip} what="alamat IP" /> : '-'}{webIp && <> <a className="link" href={webIp} target="_blank" rel="noopener noreferrer">Buka web</a></>}{d.last_ip && ip !== d.last_ip && <small> lewat {d.last_ip}</small>}</dd></div>
          <div><dt>MAC</dt><dd className="mono">{d.mac_address ? <Copyable value={d.mac_address} what="MAC" /> : '-'}</dd></div>
          <div><dt>Inform terakhir</dt><dd><Time value={d.last_inform_at} /></dd></div>
        </dl>
      </header>
      <Stale error={error} at={at} retry={reload} />
      {d.presence !== 'active' && <p className="banner" role="status">Modem tidak melapor sejak {exact(d.last_inform_at)}{presenceNote(d) ? ' (' + presenceNote(d) + ')' : ''}. Data di bawah adalah pembacaan terakhir.</p>}
      {note && <p className={'banner' + (note.tone === 'bad' ? ' bad' : note.tone === 'ok' ? ' info' : '')} role="status">{note.text}</p>}
      <Delivery deviceKey={d.device_key} tasks={tasks} wake={wake} />
      <Tabs tabs={tabs} current={tab} label="Bagian perangkat" idBase="dev" onChange={(k) => setSearch(k === 'ringkasan' ? {} : { tab: k }, { replace: true })} />
      {panel('ringkasan', <>
        <Summary state={state} manufacturer={d.manufacturer} />
        <Clients key={'cl' + d.device_key} deviceKey={d.device_key} tr181={d.data_model === 'tr181'} canOperate={canOperate} onQueued={refresh} />
        <Card title="Informasi perangkat"><dl className="facts">{facts.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v || '-'}</dd></div>)}</dl></Card>
      </>)}
      {panel('konfigurasi', <>
        <WanList key={'wan' + d.device_key} deviceKey={d.device_key} canEdit={role === 'admin'} onQueued={refresh} />
        <Config key={d.device_key} deviceKey={d.device_key} canEdit={canOperate} onQueued={refresh} />
      </>)}
      {panel('parameter', <>
        <ParamExplorer key={d.device_key} parameters={d.parameters} canOperate={canOperate} onEdit={edit} onRead={(name) => send({ rpc: 'GetParameterValues', names: [name] }, 'Pembacaan dijadwalkan')} />
        {canOperate && (
          <Card title="Ubah parameter">
            <form className="formrow" onSubmit={change}>
              <Field label="Path parameter"><input className="mono" placeholder={root + '…'} value={path} onChange={(e) => setPath(e.target.value)} /></Field>
              <Field label="Nilai baru"><input ref={valueRef} value={value} onChange={(e) => setValue(e.target.value)} /></Field>
              <Field label="Tipe"><select value={type} onChange={(e) => setType(e.target.value)}>{TYPES.map((t) => <option key={t}>{t}</option>)}</select></Field>
              <button type="submit" className="btn">Ubah parameter</button>
            </form>
          </Card>
        )}
      </>)}
      {canOperate && panel('diagnostik', <Diagnostics key={d.device_key} deviceKey={d.device_key} deviceId={d.id} tr181={d.data_model === 'tr181'} onQueued={refresh} />)}
      {panel('otomasi', <>
        <Workflows key={'wf' + d.device_key} deviceKey={d.device_key} manufacturer={d.manufacturer ?? ''} canEdit={canOperate} />
        <PortForward key={'pf' + d.device_key} deviceKey={d.device_key} canEdit={canOperate} onQueued={refresh} />
        <div className="panel only-empty"><Empty>Tidak ada workflow atau port forwarding untuk modem ini.</Empty></div>
      </>)}
      {panel('tugas', <>
        <Card title="Tugas terakhir" flush><TaskTable tasks={tasks} onChange={reload} /></Card>
        <Card title="Gangguan" flush>
          {faults.length ? <ul className="feed">{faults.map((f) => <li key={f.task_id}><a><span>{f.fault_string || f.rpc}</span><small>#{f.task_id} {f.rpc}{f.fault_code != null && ', kode ' + f.fault_code}, <Time value={f.finished_at} /></small></a></li>)}</ul> : <Empty>Tidak ada gangguan untuk modem ini.</Empty>}
        </Card>
      </>)}
      {canOperate && panel('pemeliharaan', <>
        {role === 'admin' && <Maintenance key={'mt' + d.device_key} deviceKey={d.device_key} model={d.product_class ?? ''} onQueued={refresh} />}
        <Card title="Aksi yang mengganggu layanan" className="danger-zone">
          <p className="muted">Reboot memutus layanan pelanggan sebentar. Bersihkan antrean membatalkan semua tugas yang belum dikirim.</p>
          <div className="actions save">
            <button type="button" className="btn danger" onClick={reboot}><Power size={16} aria-hidden="true" />Reboot modem</button>
            <button type="button" className="btn" onClick={clear}><Trash2 size={16} aria-hidden="true" />Bersihkan antrean</button>
          </div>
        </Card>
        {role === 'admin' && (
          <Card title="Hapus dari ACS">
            <p className="muted">{REMOVE_TEXT} Agar tidak kembali, ganti atau kosongkan URL ACS di modem lebih dulu.</p>
            <div className="actions save"><button type="button" className="btn danger" onClick={remove}><Trash2 size={16} aria-hidden="true" />Hapus modem ini</button></div>
          </Card>
        )}
      </>)}
    </>
  );
}

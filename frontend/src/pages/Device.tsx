import { useCallback, useRef, useState, type FormEvent } from 'react';
import { Link, useParams } from 'react-router-dom';
import { ArrowLeft, Plug, Power, RotateCw, Trash2 } from 'lucide-react';
import { api, exact, useLoad } from '../api';
import { Card, Empty, Field, Loading, PageHead, Pager, PresenceBadge, useAsk, useMe } from '../ui';
import type { Device as DeviceT, Param, StateItem, Task } from '../types';
import Diagnostics from '../device/Diagnostics';
import Summary from '../device/Summary';
import Config from '../device/Config';
import Tags from '../device/Tags';
import Workflows from '../device/Workflows';
import Maintenance from '../device/Maintenance';
import PortForward from '../device/PortForward';
import { TaskTable } from './Tasks';

const PER = 100;
const TYPES = ['string', 'unsignedInt', 'int', 'boolean'];
type Note = { text: string; tone: 'ok' | 'warn' | 'bad' } | null;

export default function Device() {
  const { key = '' } = useParams();
  const enc = encodeURIComponent(key);
  const { data, error, reload } = useLoad(() => Promise.all([
    api<DeviceT & { parameters: Param[]; secret_paths: string[] }>('/devices/' + enc), api<{ tasks: Task[] }>(`/tasks?limit=10&device_key=${enc}`),
    api<{ state: StateItem[] }>(`/devices/${enc}/state`),
  ]), [key]);
  const ask = useAsk();
  const role = useMe().role;
  const canOperate = role !== 'viewer';
  const [note, setNote] = useState<Note>(null);
  const [path, setPath] = useState('');
  const [value, setValue] = useState('');
  const [type, setType] = useState('string');
  const [filter, setFilter] = useState('');
  const [page, setPage] = useState(1);
  const valueRef = useRef<HTMLInputElement>(null);
  // Identitas tetap agar polling diagnostik tidak diulang dari awal setiap render.
  const reloadRef = useRef(reload);
  reloadRef.current = reload;
  const refresh = useCallback(() => reloadRef.current(), []);
  if (!data) return <Loading error={error} />;
  const [d, { tasks }, { state }] = data;
  const root = d.data_model === 'tr181' ? 'Device.' : 'InternetGatewayDevice.';

  const run = async (fn: () => Promise<Note>) => {
    try { setNote(await fn()); reload(); } catch (e) { setNote({ text: (e as Error).message, tone: 'bad' }); }
  };
  const send = (request: object, done: string) => run(async () => {
    const t = await api<{ id?: number; task_id?: number }>('/tasks', { method: 'POST', body: { device_key: d.device_key, request, created_by: 'web', expires_in_secs: 3600 } });
    return { text: `${done} (tugas #${t.id || t.task_id}). Dijalankan saat modem terhubung.`, tone: 'ok' };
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
    valueRef.current?.scrollIntoView({ block: 'center' });
    valueRef.current?.focus();
  };

  const needle = filter.trim().toLowerCase();
  const hits = needle ? d.parameters.filter((p) => (p.path + ' ' + (p.value ?? '')).toLowerCase().includes(needle)) : d.parameters;
  const facts = [['Produsen', d.manufacturer], ['Model', d.model_name], ['Firmware', d.software_version], ['MAC', d.mac_address], ['Alamat IP', d.last_ip],
    ['Data model', d.data_model], ['Inform terakhir', exact(d.last_inform_at)], ['Boot terakhir', exact(d.last_boot_at)], ['Pertama terlihat', exact(d.first_seen_at)], ['Jumlah Inform', d.inform_count]] as const;

  return (
    <>
      <Link to="/perangkat" className="back"><ArrowLeft size={16} />Perangkat</Link>
      <PageHead title={<span className="mono">{d.serial_number}</span>} sub={[d.manufacturer, d.model_name].filter(Boolean).join(' ')}><PresenceBadge value={d.presence} /></PageHead>
      <Card title="Informasi">
        <dl className="facts">{facts.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v || '-'}</dd></div>)}</dl>
      </Card>
      <Tags deviceKey={d.device_key} canEdit={canOperate} />
      <Summary state={state} />
      <Config key={d.device_key} deviceKey={d.device_key} canEdit={canOperate} onQueued={refresh} />
      <Workflows key={'wf' + d.device_key} deviceKey={d.device_key} manufacturer={d.manufacturer ?? ''} canEdit={canOperate} />
      <PortForward key={'pf' + d.device_key} deviceKey={d.device_key} canEdit={canOperate} onQueued={refresh} />
      {role === 'admin' && <Maintenance key={'mt' + d.device_key} deviceKey={d.device_key} model={d.product_class ?? ''} onQueued={refresh} />}
      {canOperate && (
        <Card title="Aksi">
          <div className="actions">
            <button type="button" className="btn primary" onClick={connect}><Plug size={16} />Minta koneksi sekarang</button>
            <button type="button" className="btn" onClick={() => send({ rpc: 'GetParameterValues', names: [root] }, 'Penyegaran dijadwalkan')}><RotateCw size={16} />Segarkan parameter</button>
            <button type="button" className="btn" onClick={clear}><Trash2 size={16} />Bersihkan antrean</button>
            <button type="button" className="btn danger" onClick={reboot}><Power size={16} />Reboot modem</button>
          </div>
          <form className="formrow" onSubmit={change}>
            <Field label="Path parameter"><input className="mono" placeholder={root + '…'} value={path} onChange={(e) => setPath(e.target.value)} /></Field>
            <Field label="Nilai baru"><input ref={valueRef} value={value} onChange={(e) => setValue(e.target.value)} /></Field>
            <Field label="Tipe"><select value={type} onChange={(e) => setType(e.target.value)}>{TYPES.map((t) => <option key={t}>{t}</option>)}</select></Field>
            <button type="submit" className="btn">Ubah parameter</button>
          </form>
          {note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
        </Card>
      )}
      {canOperate && (
        <>
          <Diagnostics key={d.device_key} deviceKey={d.device_key} deviceId={d.id} tr181={d.data_model === 'tr181'} onQueued={refresh} />
        </>
      )}
      {tasks.length > 0 && <Card title="Tugas terakhir" flush><TaskTable tasks={tasks} onChange={reload} /></Card>}
      <Card title="Parameter" aside={<span className="muted">{d.parameters.length >= 5000 ? '5.000 pertama' : d.parameters.length + ' parameter'}</span>} flush>
        <div className="pad"><Field label="Saring parameter"><input type="search" placeholder="mis. SSID, PPPoE, Uptime" value={filter} onChange={(e) => { setFilter(e.target.value); setPage(1); }} /></Field></div>
        {hits.length ? (
          <table className="table params">
            <tbody>{hits.slice((page - 1) * PER, page * PER).map((p) => (
              <tr key={p.path}>
                <td data-label="Path" className="mono muted">{p.path}</td>
                <td data-label="Nilai">{p.value || '-'}</td>
                <td className="end">{canOperate && p.writable !== false && <button type="button" className="btn small" onClick={() => edit(p)}>Ubah</button>}</td>
              </tr>
            ))}</tbody>
          </table>
        ) : <Empty>Tidak ada parameter yang cocok.</Empty>}
      </Card>
      <Pager page={page} per={PER} total={hits.length} go={setPage} />
    </>
  );
}

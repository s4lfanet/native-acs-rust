import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { api } from '../api';
import { Card, Field } from '../ui';
import type { Param, Task } from '../types';

type Kind = 'ping' | 'trace';
type Run = { id: number; kind: Kind; host: string; since: number };
const WAIT_MS = 120_000;
const object = (kind: Kind, tr181: boolean) => tr181
  ? `Device.IP.Diagnostics.${kind === 'ping' ? 'IPPing' : 'TraceRoute'}.`
  : `InternetGatewayDevice.${kind === 'ping' ? 'IPPing' : 'TraceRoute'}Diagnostics.`;

function Result({ run, fields }: { run: Run; fields: Record<string, string> }) {
  const state = fields.DiagnosticsState || '';
  if (!state.startsWith('Complete')) return <p className="msg warn">Modem melaporkan: {state || 'tanpa status'}</p>;
  if (run.kind === 'ping') {
    const items = [['Berhasil', fields.SuccessCount], ['Gagal', fields.FailureCount], ['Rata-rata', ms(fields.AverageResponseTime)], ['Tercepat', ms(fields.MinimumResponseTime)], ['Terlambat', ms(fields.MaximumResponseTime)]];
    return <dl className="facts">{items.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v || '-'}</dd></div>)}</dl>;
  }
  const count = Number(fields.NumberOfRouteHops || fields.RouteHopsNumberOfEntries || 0);
  return (
    <table className="table">
      <thead><tr><th>Lompatan</th><th>Host</th><th>Alamat</th><th>Waktu (ms)</th></tr></thead>
      <tbody>{Array.from({ length: count }, (_, i) => {
        const at = (...names: string[]) => names.map((n) => fields[`RouteHops.${i + 1}.${n}`]).find(Boolean) || '-';
        return <tr key={i}><td data-label="Lompatan">{i + 1}</td><td data-label="Host" className="mono">{at('HopHost', 'Host')}</td><td data-label="Alamat" className="mono">{at('HopHostAddress', 'HostAddress')}</td><td data-label="Waktu (ms)">{at('HopRTTimes', 'RTTimes')}</td></tr>;
      })}</tbody>
    </table>
  );
}
const ms = (v?: string) => (v ? v + ' ms' : '');

export default function Diagnostics({ deviceKey, deviceId, tr181, onQueued }: { deviceKey: string; deviceId: number; tr181: boolean; onQueued: () => void }) {
  const enc = encodeURIComponent(deviceKey);
  const [host, setHost] = useState('8.8.8.8');
  const [run, setRun] = useState<Run | null>(null);
  const [fields, setFields] = useState<Record<string, string> | null>(null);
  const [status, setStatus] = useState<{ text: string; tone: 'ok' | 'warn' | 'bad' } | null>(null);
  const waiting = !!run && !fields && status?.tone === 'ok';

  const start = async (kind: Kind) => {
    const target = host.trim();
    if (!target || /\s/.test(target) || target.length > 256) return setStatus({ text: 'Isi alamat tujuan tanpa spasi.', tone: 'warn' });
    const root = object(kind, tr181);
    const params = [{ name: root + 'Host', value: target, xsd_type: 'string' }];
    if (kind === 'ping') params.push({ name: root + 'NumberOfRepetitions', value: '4', xsd_type: 'unsignedInt' });
    params.push({ name: root + 'DiagnosticsState', value: 'Requested', xsd_type: 'string' });
    try {
      const t = await api<{ id: number }>('/tasks', { method: 'POST', body: { device_key: deviceKey, request: { rpc: 'SetParameterValues', params, parameter_key: 'diag-' + Date.now() }, created_by: 'web', expires_in_secs: 600 } });
      setFields(null);
      setRun({ id: t.id, kind, host: target, since: Date.now() });
      setStatus({ text: 'Menunggu modem menjalankan tes…', tone: 'ok' });
      onQueued();
      // Gagal memanggil modem tidak membatalkan tes: tugas tetap jalan saat modem terhubung sendiri.
      await api(`/devices/${deviceId}/connection-request`, { method: 'POST', body: {} }).catch(() => undefined);
    } catch (e) { setStatus({ text: (e as Error).message, tone: 'bad' }); }
  };

  const check = useCallback(async (current: Run) => {
    const { tasks } = await api<{ tasks: Task[] }>(`/tasks?limit=50&device_key=${enc}`);
    const sent = tasks.find((t) => t.id === current.id);
    if (sent && ['failed', 'cancelled', 'expired', 'unknown'].includes(sent.status)) return setStatus({ text: 'Tes gagal dikirim: ' + (sent.fault_string || sent.status), tone: 'bad' });
    const read = tasks.find((t) => t.idempotency_key === `diag-${current.id}`);
    if (read?.status === 'completed') {
      const root = object(current.kind, tr181);
      const d = await api<{ parameters: Param[] }>(`/devices/${enc}?prefix=${encodeURIComponent(root)}`);
      setFields(Object.fromEntries(d.parameters.map((p) => [p.path.slice(root.length), p.value ?? ''])));
      setStatus(null);
      return onQueued();
    }
    if (read && read.status !== 'queued' && read.status !== 'running') return setStatus({ text: 'Hasil tidak bisa dibaca: ' + (read.fault_string || read.status), tone: 'bad' });
    if (Date.now() - current.since > WAIT_MS) setStatus({ text: 'Belum ada hasil. Modem mungkin belum terhubung.', tone: 'warn' });
  }, [enc, tr181, onQueued]);

  useEffect(() => {
    if (!waiting) return;
    const timer = setInterval(() => { check(run).catch((e: Error) => setStatus({ text: e.message, tone: 'bad' })); }, 3000);
    return () => clearInterval(timer);
  }, [waiting, run, check]);

  const submit = (e: FormEvent) => { e.preventDefault(); start('ping'); };
  return (
    <Card title="Ping & traceroute dari modem">
      <form className="formrow" onSubmit={submit}>
        <Field label="Alamat tujuan"><input className="mono" value={host} onChange={(e) => setHost(e.target.value)} /></Field>
        <button type="submit" className="btn" disabled={waiting}>Ping</button>
        <button type="button" className="btn" disabled={waiting} onClick={() => start('trace')}>Traceroute</button>
        {run && !fields && status?.tone === 'warn' && <button type="button" className="btn" onClick={() => { setRun({ ...run, since: Date.now() }); setStatus({ text: 'Menunggu modem menjalankan tes…', tone: 'ok' }); }}>Cek lagi</button>}
      </form>
      {status && <p className={'msg ' + status.tone} role="status">{status.text}</p>}
      {run && fields && <><p className="muted">{run.kind === 'ping' ? 'Ping' : 'Traceroute'} ke <span className="mono">{run.host}</span></p><Result run={run} fields={fields} /></>}
    </Card>
  );
}

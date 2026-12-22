import { Link, useSearchParams } from 'react-router-dom';
import { api, useLoad } from '../api';
import { Badge, Card, Empty, Field, Loading, PageHead, Pager, STATUS, Time, useAsk, useMe } from '../ui';
import type { Task } from '../types';

const PER = 50;

export function TaskTable({ tasks, onChange }: { tasks: Task[]; onChange: () => void }) {
  const ask = useAsk();
  const canOperate = useMe().role !== 'viewer';
  const cancel = async (id: number) => {
    if (!await ask({ title: `Batalkan tugas #${id}?`, ok: 'Batalkan tugas', danger: true })) return;
    try { await api(`/tasks/${id}/cancel`, { method: 'POST', body: { by: 'web' } }); } catch (e) { await ask({ title: 'Gagal membatalkan', text: (e as Error).message, ok: 'Tutup' }); }
    onChange();
  };
  if (!tasks.length) return <Empty>Belum ada tugas.</Empty>;
  return (
    <table className="table">
      <thead><tr><th>Tugas</th><th>Perangkat</th><th>Perintah</th><th>Dibuat</th><th>Status</th><th>Keterangan</th><th /></tr></thead>
      <tbody>{tasks.map((t) => (
        <tr key={t.id}>
          <td data-label="Tugas" className="mono">#{t.id}</td>
          <td data-label="Perangkat"><Link className="mono" to={'/perangkat/' + encodeURIComponent(t.device_key)}>{t.device_key}</Link></td>
          <td data-label="Perintah">{t.rpc}</td>
          <td data-label="Dibuat"><Time value={t.created_at} /></td>
          <td data-label="Status"><Badge kind={t.status}>{STATUS[t.status] || t.status}</Badge></td>
          <td data-label="Keterangan" className="muted">{t.fault_string || '-'}</td>
          <td className="end">{t.status === 'queued' && canOperate && <button type="button" className="btn small" onClick={() => cancel(t.id)}>Batalkan</button>}</td>
        </tr>
      ))}</tbody>
    </table>
  );
}

export default function Tasks() {
  const [params, setParams] = useSearchParams();
  const page = Number(params.get('page')) || 1, status = params.get('status') || '';
  const { data, error, reload } = useLoad(() => {
    const p = new URLSearchParams({ limit: String(PER), offset: String((page - 1) * PER) });
    if (status) p.set('status', status);
    return api<{ tasks: Task[]; total: number }>('/tasks?' + p);
  }, [page, status], true);
  const go = (s: string, n = 1) => setParams({ ...(s && { status: s }), ...(n > 1 && { page: String(n) }) });
  return (
    <>
      <PageHead title="Tugas" sub="Perintah yang dikirim ke modem">
        <Field label="Status"><select value={status} onChange={(e) => go(e.target.value)}><option value="">Semua</option>{Object.entries(STATUS).map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select></Field>
      </PageHead>
      {!data ? <Loading error={error} /> : (
        <><Card flush><TaskTable tasks={data.tasks} onChange={reload} /></Card><Pager page={page} per={PER} total={data.total} go={(n) => go(status, n)} /></>
      )}
    </>
  );
}

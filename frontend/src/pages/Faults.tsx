import { useState, type FormEvent } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { api, useLoad } from '../api';
import { Badge, Card, Empty, Field, Loading, Long, PageHead, Pager, STATUS, Stale, Time } from '../ui';
import type { Fault } from '../types';

const PER = 50;

export default function Faults() {
  const [params, setParams] = useSearchParams();
  const page = Number(params.get('page')) || 1, code = params.get('code') || '';
  const [text, setText] = useState(code);
  const { data, error, at, reload } = useLoad(() => {
    const p = new URLSearchParams({ per_page: String(PER), page: String(page) });
    if (code) p.set('code', code);
    return api<{ faults: Fault[]; total: number }>('/faults?' + p);
  }, [page, code], true);
  const submit = (e: FormEvent) => { e.preventDefault(); const c = text.replace(/\D/g, ''); setParams(c ? { code: c } : {}); };
  return (
    <>
      <PageHead title="Gangguan" sub="Tugas yang gagal atau hasilnya tidak pasti">
        <form className="formrow" onSubmit={submit}><Field label="Kode fault"><input inputMode="numeric" placeholder="mis. 9005" value={text} onChange={(e) => setText(e.target.value)} /></Field><button type="submit" className="btn">Saring</button></form>
      </PageHead>
      {!data ? <Loading error={error} retry={reload} /> : (
        <>
          <Stale error={error} at={at} retry={reload} />
          <Card flush>{data.faults.length ? (
            <table className="table">
              <thead><tr><th>Tugas</th><th>Perangkat</th><th>Operasi</th><th>Selesai</th><th>Status</th><th>Kode</th><th>Pesan</th></tr></thead>
              <tbody>{data.faults.map((f) => (
                <tr key={f.task_id}>
                  <td data-label="Tugas" className="mono">#{f.task_id}</td>
                  <td data-label="Perangkat"><Link className="link mono" to={'/perangkat/' + encodeURIComponent(f.device_key)}>{f.device_key}</Link></td>
                  <td data-label="Operasi">{f.rpc}</td>
                  <td data-label="Selesai"><Time value={f.finished_at} /></td>
                  <td data-label="Status"><Badge kind={f.status}>{STATUS[f.status] || f.status}</Badge></td>
                  <td data-label="Kode" className="mono">{f.fault_code ?? '-'}</td>
                  <td data-label="Pesan">{f.fault_string ? <Long text={f.fault_string} /> : '-'}</td>
                </tr>
              ))}</tbody>
            </table>
          ) : <Empty>Tidak ada gangguan.</Empty>}</Card>
          <Pager page={page} per={PER} total={data.total} go={(n) => setParams({ ...(code && { code }), ...(n > 1 && { page: String(n) }) })} />
        </>
      )}
    </>
  );
}

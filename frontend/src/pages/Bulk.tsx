import { useState, type FormEvent } from 'react';
import { api, useLoad } from '../api';
import { Badge, Card, Empty, Field, Loading, PageHead, Time, useAsk } from '../ui';
import { loadFirmware } from './Firmware';
import { EMPTY_SET, SetFields, setBody, type SetValues } from '../bulk/SetFields';

type Job = { id: number; action: string; label: string; total: number; cancelled: boolean; created_by: string; created_at: string; counts: Record<string, number> };
type Item = { device_key: string; status: string; note: string };
type Preview = { count: number; max: number; devices: { device_key: string; model: string }[]; warnings: string[]; confirm: string | null };
const ACTIONS = new Map([
  ['refresh', { name: 'Ambil parameter', text: 'Hanya membaca parameter.' }],
  ['reboot', { name: 'Reboot', text: 'Sambungan pelanggan terputus selama modem restart.' }],
  ['firmware', { name: 'Pasang firmware', text: 'Modem akan memasang firmware lalu restart. Jangan matikan modem selama proses.' }],
  ['uplink', { name: 'Ubah mode uplink (Huawei)', text: 'Modem belum di-reboot.' }],
  ['acs_url', { name: 'Ganti URL ACS', text: 'Modem pindah ke server lain.' }],
  ['web_account', { name: 'Ganti akun web modem', text: 'Akun lama tidak bisa dipakai lagi untuk masuk ke halaman modem.' }],
]);
export const RESULT = new Map([['queued', ['queued', 'Antre']], ['running', ['running', 'Berjalan']], ['downloading', ['running', 'Menunggu modem memasang']], ['completed', ['completed', 'Selesai']], ['failed', ['failed', 'Gagal']], ['skipped', ['', 'Dilewati']], ['cancelled', ['', 'Dibatalkan']]]);

export default function Bulk() {
  const firmware = useLoad(loadFirmware, []);
  const tags = useLoad(() => api<{ tags: { tag: string; count: number }[] }>('/tags'), []);
  const jobs = useLoad(() => api<{ jobs: Job[] }>('/bulk'), [], true);
  const ask = useAsk();
  const [action, setAction] = useState('refresh');
  const [fw, setFw] = useState('');
  const [set, setSet] = useState<SetValues>(EMPTY_SET);
  const [filter, setFilter] = useState({ tag: '', model: '', manufacturer: '', online_only: true, all: false });
  const [preview, setPreview] = useState<Preview | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const change = (next: Partial<typeof filter>) => { setFilter({ ...filter, ...next }); setPreview(null); };
  const body = (expect?: number, confirm?: string) => ({ action, firmware_id: action === 'firmware' ? Number(fw) : null, set: setBody(action, set), filter, expect, confirm });
  const look = async (e: FormEvent) => {
    e.preventDefault();
    try { setPreview(await api<Preview>('/bulk', { method: 'POST', body: body() })); setError(''); } catch (err) { setPreview(null); setError((err as Error).message); }
  };
  const run = async () => {
    if (!preview || busy) return;
    const target = [filter.tag && 'tag ' + filter.tag, filter.model && 'model ' + filter.model, filter.manufacturer && 'produsen ' + filter.manufacturer, action === 'uplink' && 'hanya Huawei', filter.online_only && 'hanya yang aktif'].filter(Boolean).join(', ') || 'semua modem';
    const { name, text } = ACTIONS.get(action)!;
    const answer = await ask({ title: `${name} pada ${preview.count} modem?`, text: `Target: ${target}. ${text}`, ok: 'Jalankan', danger: action !== 'refresh', word: preview.confirm ?? undefined });
    if (!answer) return;
    setBusy(true);
    try { await api('/bulk', { method: 'POST', body: body(preview.count, preview.confirm ? answer : undefined) }); setPreview(null); setSet({ ...set, password: '' }); setError(''); jobs.reload(); } catch (err) { setError((err as Error).message); }
    setBusy(false);
  };
  return (
    <>
      <PageHead title="Operasi massal" sub="Modem dipanggil bertahap; yang tidak terjangkau mengerjakannya saat melapor" />
      <Card title="Operasi baru">
        <form onSubmit={look}>
          <section className="group">
            <header><h3>Aksi</h3><p>Yang dilakukan pada setiap modem target.</p></header>
            <div className="fields">
              <Field label="Jenis aksi"><select value={action} onChange={(e) => { setAction(e.target.value); setSet(EMPTY_SET); setPreview(null); }}>{[...ACTIONS].map(([key, a]) => <option key={key} value={key}>{a.name}</option>)}</select></Field>
              {action === 'firmware' && <Field label="Firmware"><select required value={fw} onChange={(e) => { setFw(e.target.value); setPreview(null); }}><option value="">Pilih…</option>{firmware.data?.firmware.map((f) => <option key={f.id} value={f.id}>{f.name} ({f.model})</option>)}</select></Field>}
              <SetFields action={action} value={set} change={(next) => { setSet({ ...set, ...next }); setPreview(null); }} />
            </div>
          </section>
          <section className="group">
            <header><h3>Target</h3><p>Isi minimal satu saringan, atau centang Semua modem.</p></header>
            <div>
              <div className="fields">
                <Field label="Tag"><select value={filter.tag} onChange={(e) => change({ tag: e.target.value })}><option value="">Semua</option>{tags.data?.tags.map((t) => <option key={t.tag} value={t.tag}>{t.tag}</option>)}</select></Field>
                <Field label="Model"><input placeholder="product class" value={filter.model} onChange={(e) => change({ model: e.target.value })} /></Field>
                <Field label="Produsen"><input placeholder="mis. ZTE" value={filter.manufacturer} onChange={(e) => change({ manufacturer: e.target.value })} /></Field>
              </div>
              <div className="checks">
                <label><input type="checkbox" checked={filter.online_only} onChange={(e) => change({ online_only: e.target.checked })} />Hanya yang aktif</label>
                <label><input type="checkbox" checked={filter.all} onChange={(e) => change({ all: e.target.checked })} />Semua modem</label>
              </div>
            </div>
          </section>
          <div className="actions end"><button type="submit" className="btn primary">Pratinjau target</button></div>
        </form>
        {preview && (
          <div className="preview">
            <p><strong>{preview.count} modem</strong> cocok{preview.count > preview.max ? `, melebihi batas ${preview.max}` : ''}.</p>
            <p className="mono muted">{preview.devices.slice(0, 8).map((d) => d.device_key).join('\n')}{preview.count > 8 ? `\n…dan ${preview.count - 8} lainnya` : ''}</p>
            {preview.count > 0 && preview.warnings.length > 0 && <ul className="warnings">{preview.warnings.map((w) => <li key={w}>{w}</li>)}</ul>}
            {preview.count > 0 && preview.count <= preview.max && <button type="button" className="btn primary" disabled={busy} onClick={run}>{busy ? 'Mengirim…' : `Jalankan pada ${preview.count} modem`}</button>}
          </div>
        )}
        {error && <p className="msg bad" role="alert">{error}</p>}
      </Card>
      <Card title="Riwayat">
        {!jobs.data ? <Loading error={jobs.error} retry={jobs.reload} /> : !jobs.data.jobs.length ? <Empty>Belum ada aksi massal.</Empty> : jobs.data.jobs.map((j) => <JobRow key={j.id} job={j} reload={jobs.reload} />)}
      </Card>
    </>
  );
}

function JobRow({ job, reload }: { job: Job; reload: () => void }) {
  const ask = useAsk();
  const [items, setItems] = useState<Item[] | null>(null);
  const [error, setError] = useState('');
  const toggle = async () => {
    if (items) return setItems(null);
    try { setItems((await api<{ items: Item[] }>(`/bulk/${job.id}`)).items); setError(''); } catch (e) { setError((e as Error).message); }
  };
  const cancel = async () => {
    if (!await ask({ title: 'Batalkan yang masih antre?', text: 'Tugas yang sudah dikirim ke modem tidak bisa ditarik.', ok: 'Batalkan tugas', danger: true })) return;
    try { await api(`/bulk/${job.id}/cancel`, { method: 'POST' }); setItems(null); reload(); } catch (e) { setError((e as Error).message); }
  };
  const reboot = async () => {
    try {
      const { items: all } = await api<{ items: Item[] }>(`/bulk/${job.id}`);
      const devices = all.filter((i) => i.status === 'completed').map((i) => i.device_key);
      if (!await ask({ title: `Reboot ${devices.length} modem?`, text: 'Mode uplink baru mulai berlaku. Modem yang modenya tidak cocok dengan OLT akan putus dan hanya bisa dipulihkan di lokasi.', ok: 'Reboot', danger: true, word: 'REBOOT' })) return;
      await api('/bulk', { method: 'POST', body: { action: 'reboot', filter: { devices }, expect: devices.length } });
      setError('');
      reload();
    } catch (e) { setError((e as Error).message); }
  };
  return (
    <div className="run">
      <p><strong>{job.label}</strong> <span className="muted">{job.total} modem, {job.created_by}, <Time value={job.created_at} /></span></p>
      <p>{Object.entries(job.counts).map(([k, n]) => <Badge key={k} kind={RESULT.get(k)?.[0] ?? ''}>{n} {RESULT.get(k)?.[1] ?? k}</Badge>)}</p>
      <div className="actions">
        <button type="button" className="btn small" aria-expanded={!!items} onClick={toggle}>{items ? 'Tutup' : 'Rincian'}</button>
        {job.action === 'uplink' && !!job.counts.completed && <button type="button" className="btn small danger" onClick={reboot}>Reboot yang tersimpan</button>}
        {!!job.counts.queued && <button type="button" className="btn small danger" onClick={cancel}>Batalkan antrean</button>}
      </div>
      {items?.map((i) => <p className="item" key={i.device_key}><Badge kind={RESULT.get(i.status)?.[0] ?? ''}>{RESULT.get(i.status)?.[1] ?? i.status}</Badge> <span className="mono">{i.device_key}</span> <span className="muted">{i.note}</span></p>)}
      {error && <p className="msg bad" role="alert">{error}</p>}
    </div>
  );
}

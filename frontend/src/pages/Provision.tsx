import { useState, type FormEvent } from 'react';
import { Plus, Trash2 } from 'lucide-react';
import { api, useLoad } from '../api';
import { Badge, Card, Empty, Field, Loading, PageHead, useAsk, useMe } from '../ui';

type Item = { path: string; value: string; type: string; secret: boolean; optional?: boolean; manufacturers?: string; products?: string; skip_products?: string };
export type Rule = {
  id: number; builtin_key: string | null; name: string; description: string; enabled: boolean; mode: 'dry_run' | 'apply';
  data_model: string; manufacturers: string; products: string; skip_products: string; params: Item[];
  vars: Record<string, { secret: boolean; has_value: boolean; value: string }>; counts: Record<string, number>;
};
type Preview = { devices: number; would_change: number; ok: number; blocked: number; failed: number; sample: { device_key: string; serial: string; changes: { path: string; secret: boolean; value: string | null }[] }[] };

const COUNT: Record<string, string> = { ok: 'sesuai', applied: 'diterapkan', dry_run: 'akan berubah', blocked: 'tertahan', failed: 'gagal' };
export const stateLabel = (x: { enabled: boolean; mode: string }) => (!x.enabled ? 'Nonaktif' : x.mode === 'apply' ? 'Menerapkan' : 'Uji coba');
export const stateTone = (x: { enabled: boolean; mode: string }) => (!x.enabled ? '' : x.mode === 'apply' ? 'completed' : 'queued');

export default function Provision() {
  const { data, error, reload } = useLoad(() => api<{ rules: Rule[] }>('/automation/rules'), []);
  const [open, setOpen] = useState<number | 'new' | null>(null);
  const [note, setNote] = useState('');
  const admin = useMe().role === 'admin';
  const seed = async () => {
    try { const r = await api<{ created: number }>('/automation/seed', { method: 'POST' }); setNote(r.created ? `${r.created} preset bawaan dipasang` : 'Bawaan sudah lengkap'); reload(); } catch (e) { setNote((e as Error).message); }
  };
  const done = () => { setOpen(null); reload(); };
  return (
    <>
      <PageHead title="Provisioning" sub="Nilai yang harus dimiliki modem. Aturan baru tidak menulis apa pun sebelum diset “Terapkan”.">
        {admin && <div className="actions"><button type="button" className="btn" onClick={seed}>Pulihkan bawaan</button><button type="button" className="btn primary" onClick={() => setOpen('new')}><Plus size={16} />Aturan baru</button></div>}
      </PageHead>
      {note && <p className="muted" role="status">{note}</p>}
      {open === 'new' && <Editor done={done} />}
      {!data ? <Loading error={error} retry={reload} /> : (
        <Card title="Aturan">
          {!data.rules.length && <Empty>Belum ada aturan provision.</Empty>}
          {data.rules.map((r) => (
            <div key={r.id} className="row">
              <div className="stack">
                <div>
                  <p className="list-title"><strong>{r.name}</strong><Badge kind={stateTone(r)}>{stateLabel(r)}</Badge></p>
                  {r.description && <p className="muted">{r.description}</p>}
                  <p className="muted">{r.params.length} parameter{Object.entries(r.counts).map(([k, n]) => `, ${n} ${COUNT[k] || k}`).join('')}</p>
                </div>
                {open === r.id && <Editor rule={r} done={done} />}
              </div>
              {open !== r.id && <button type="button" className="btn small" onClick={() => setOpen(r.id)}>{admin ? 'Atur' : 'Lihat'}</button>}
            </div>
          ))}
        </Card>
      )}
    </>
  );
}

function Editor({ rule, done }: { rule?: Rule; done: () => void }) {
  const admin = useMe().role === 'admin';
  const ask = useAsk();
  const [name, setName] = useState(rule?.name ?? '');
  const [enabled, setEnabled] = useState(rule?.enabled ?? false);
  const [mode, setMode] = useState<string>(rule?.mode ?? 'dry_run');
  const [filter, setFilter] = useState({ data_model: rule?.data_model ?? '', manufacturers: rule?.manufacturers ?? '', products: rule?.products ?? '', skip_products: rule?.skip_products ?? '' });
  const [params, setParams] = useState<Item[]>(rule?.params ?? [{ path: '', value: '', type: 'string', secret: false }]);
  const [vars, setVars] = useState<Record<string, string>>(() => Object.fromEntries(Object.entries(rule?.vars ?? {}).map(([k, v]) => [k, v.value])));
  const [preview, setPreview] = useState<Preview | null>(null);
  const [error, setError] = useState('');
  const item = (i: number, next: Partial<Item>) => setParams(params.map((p, j) => (j === i ? { ...p, ...next } : p)));
  const [busy, setBusy] = useState(false);
  const save = async (e: FormEvent) => {
    e.preventDefault();
    const live = enabled && mode === 'apply' && !(rule?.enabled && rule.mode === 'apply');
    if (live && !await ask({ title: 'Terapkan aturan ke modem?', text: 'Modem online yang cocok akan diubah otomatis. Coba “Pratinjau” dulu bila ragu.', ok: 'Terapkan', danger: true })) return;
    const body = { name, enabled, mode, ...filter, params: params.filter((p) => p.path.trim()), vars: rule ? vars : {}, confirm: live };
    setBusy(true);
    try {
      await api(rule ? `/automation/rules/${rule.id}` : '/automation/rules', { method: rule ? 'PUT' : 'POST', body });
      done();
    } catch (err) { setError((err as Error).message); setBusy(false); }
  };
  const run = async () => { try { setPreview(await api<Preview>(`/automation/rules/${rule!.id}/preview`, { method: 'POST' })); setError(''); } catch (e) { setError((e as Error).message); } };
  const remove = async () => {
    if (!await ask({ title: 'Hapus aturan ini?', text: rule!.name, ok: 'Hapus', danger: true })) return;
    try { await api(`/automation/rules/${rule!.id}`, { method: 'DELETE' }); done(); } catch (e) { setError((e as Error).message); }
  };
  const form = (
    <form className="editor" onSubmit={save}>
      <fieldset disabled={!admin}>
        <div className="fields">
          <Field label="Nama aturan"><input required maxLength={120} value={name} onChange={(e) => setName(e.target.value)} /></Field>
          <Field label="Status"><select value={enabled ? '1' : '0'} onChange={(e) => setEnabled(e.target.value === '1')}><option value="0">Nonaktif</option><option value="1">Aktif</option></select></Field>
          <Field label="Mode"><select value={mode} onChange={(e) => setMode(e.target.value)}><option value="dry_run">Uji coba (tidak menulis)</option><option value="apply">Terapkan ke modem</option></select></Field>
          <Field label="Data model"><select value={filter.data_model} onChange={(e) => setFilter({ ...filter, data_model: e.target.value })}><option value="">Semua</option><option value="tr098">TR-098</option><option value="tr181">TR-181</option></select></Field>
          <Field label="Produsen (pisahkan koma)"><input value={filter.manufacturers} onChange={(e) => setFilter({ ...filter, manufacturers: e.target.value })} /></Field>
          <Field label="Hanya model"><input value={filter.products} onChange={(e) => setFilter({ ...filter, products: e.target.value })} /></Field>
          <Field label="Kecuali model"><input value={filter.skip_products} onChange={(e) => setFilter({ ...filter, skip_products: e.target.value })} /></Field>
        </div>
        {rule && Object.keys(rule.vars).length > 0 && (
          <>
            <h3>Nilai variabel</h3>
            <div className="fields">{Object.entries(rule.vars).map(([k, v]) => (
              <Field key={k} label={`{${k}}`}><input type={v.secret ? 'password' : 'text'} autoComplete={v.secret ? 'new-password' : 'off'} maxLength={128} placeholder={v.secret && v.has_value ? 'Tersimpan, kosongkan bila tetap' : ''} value={vars[k] ?? ''} onChange={(e) => setVars({ ...vars, [k]: e.target.value })} /></Field>
            ))}</div>
          </>
        )}
        <h3>Parameter</h3>
        {params.map((p, i) => (
          <div className="param" key={i}>
            <input className="mono" aria-label="Path parameter" placeholder="{root}.ManagementServer.…" value={p.path} onChange={(e) => item(i, { path: e.target.value })} />
            <input aria-label="Nilai" placeholder="nilai atau {variabel}" value={p.value} onChange={(e) => item(i, { value: e.target.value })} />
            <select aria-label="Tipe" value={p.type} onChange={(e) => item(i, { type: e.target.value })}>{['string', 'boolean', 'unsignedInt', 'int'].map((t) => <option key={t}>{t}</option>)}</select>
            {admin && <button type="button" className="btn icon" aria-label="Hapus parameter" onClick={() => setParams(params.filter((_, j) => j !== i))}><Trash2 size={16} /></button>}
          </div>
        ))}
        {admin && <button type="button" className="btn small" onClick={() => setParams([...params, { path: '', value: '', type: 'string', secret: false }])}><Plus size={14} />Parameter</button>}
      </fieldset>
      <div className="actions save">
        {admin && <button type="submit" className="btn primary" disabled={busy}>Simpan</button>}
        {rule && admin && <button type="button" className="btn" onClick={run}>Pratinjau</button>}
        <button type="button" className="btn" onClick={done}>Tutup</button>
        {rule && admin && <button type="button" className="btn danger" onClick={remove}>Hapus</button>}
      </div>
      {error && <p className="msg bad" role="alert">{error}</p>}
      {preview && (
        <div className="preview" role="status">
          <p><strong>{preview.devices}</strong> modem cocok: {preview.would_change} akan diubah, {preview.ok} sudah sesuai, {preview.blocked} tertahan, {preview.failed} gagal.</p>
          {preview.sample.slice(0, 5).map((s) => (
            <details key={s.device_key}><summary className="mono">{s.serial}</summary>{s.changes.map((c) => <p className="mono" key={c.path}>{c.path} = {c.secret ? '(rahasia)' : c.value}</p>)}</details>
          ))}
          <p className="muted">Pratinjau memakai aturan yang sudah disimpan.</p>
        </div>
      )}
    </form>
  );
  return rule ? form : <Card title="Aturan baru">{form}</Card>;
}

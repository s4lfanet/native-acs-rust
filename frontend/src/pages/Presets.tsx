import { useState, type FormEvent } from 'react';
import { Plus, Trash2 } from 'lucide-react';
import { api, useLoad } from '../api';
import { Badge, Card, Empty, Field, Loading, PageHead, useAsk, useMe } from '../ui';
import { stateLabel, stateTone, type Rule } from './Provision';

type Action = { type: string; tag?: string; rule_id?: number; workflow?: string };
const WORKFLOW = new Map([['fh_acl_rules', 'ACL FiberHome'], ['zte_http_wan', 'web ZTE dari WAN']]);
type Preset = {
  id: number; name: string; enabled: boolean; mode: string; events: string; require_tag: string; data_model: string;
  manufacturers: string; products: string; skip_products: string; actions: Action[]; matched: number; executed: number;
};
type Data = { presets: Preset[]; event_codes: string[] };

const KIND: Record<string, string> = { add_tag: 'Tambah tag', remove_tag: 'Hapus tag', refresh_params: 'Ambil parameter', run_provision: 'Periksa aturan provision', run_workflow: 'Jalankan workflow' };

export default function Presets() {
  const { data, error, reload } = useLoad(() => Promise.all([api<Data>('/automation/presets'), api<{ rules: Rule[] }>('/automation/rules')]), []);
  const [open, setOpen] = useState<number | 'new' | null>(null);
  const admin = useMe().role === 'admin';
  const done = () => { setOpen(null); reload(); };
  const describe = (a: Action, rules: Rule[]) => `${KIND[a.type] || a.type}${a.tag ? ' “' + a.tag + '”' : ''}${a.rule_id ? ': ' + (rules.find((r) => r.id === a.rule_id)?.name ?? 'aturan sudah dihapus') : ''}${a.workflow ? ': ' + (WORKFLOW.get(a.workflow) ?? a.workflow) : ''}`;
  return (
    <>
      <PageHead title="Preset" sub="Yang dilakukan ACS saat modem mengirim event tertentu">
        {admin && <button type="button" className="btn primary" onClick={() => setOpen('new')}><Plus size={16} />Preset baru</button>}
      </PageHead>
      {!data ? <Loading error={error} retry={reload} /> : (
        <>
          {open === 'new' && <Editor codes={data[0].event_codes} rules={data[1].rules} done={done} />}
          <Card title="Preset">
            {!data[0].presets.length && <Empty>Belum ada preset. Bawaan bisa dipulihkan dari halaman Provisioning.</Empty>}
            {data[0].presets.map((p) => (
              <div key={p.id} className="row">
                <div className="stack">
                  <div>
                    <p className="list-title"><strong>{p.name}</strong><Badge kind={stateTone(p)}>{stateLabel(p)}</Badge></p>
                    <p>{p.actions.map((a) => describe(a, data[1].rules)).join(', lalu ')}</p>
                    <p className="muted">Event: {p.events || 'semua'}. {p.matched} cocok, {p.executed} dijalankan.</p>
                  </div>
                  {open === p.id && <Editor preset={p} codes={data[0].event_codes} rules={data[1].rules} done={done} />}
                </div>
                {admin && open !== p.id && <button type="button" className="btn small" onClick={() => setOpen(p.id)}>Atur</button>}
              </div>
            ))}
          </Card>
        </>
      )}
    </>
  );
}

function Editor({ preset, codes, rules, done }: { preset?: Preset; codes: string[]; rules: Rule[]; done: () => void }) {
  const ask = useAsk();
  const [p, setP] = useState<Omit<Preset, 'id' | 'matched' | 'executed'>>(preset ?? { name: '', enabled: false, mode: 'dry_run', events: '', require_tag: '', data_model: '', manufacturers: '', products: '', skip_products: '', actions: [{ type: 'refresh_params' }] });
  const [error, setError] = useState('');
  const set = (next: Partial<Preset>) => setP({ ...p, ...next });
  const events = p.events ? p.events.split(',').map((e) => e.trim()) : [];
  const action = (i: number, next: Action) => set({ actions: p.actions.map((a, j) => (j === i ? next : a)) });
  const save = async (e: FormEvent) => {
    e.preventDefault();
    const { name, enabled, mode, require_tag, data_model, manufacturers, products, skip_products, actions } = p;
    try {
      await api(preset ? `/automation/presets/${preset.id}` : '/automation/presets', { method: preset ? 'PUT' : 'POST', body: { name, enabled, mode, events: p.events, require_tag, data_model, manufacturers, products, skip_products, actions } });
      done();
    } catch (err) { setError((err as Error).message); }
  };
  const remove = async () => {
    if (!await ask({ title: 'Hapus preset ini?', text: preset!.name, ok: 'Hapus', danger: true })) return;
    try { await api(`/automation/presets/${preset!.id}`, { method: 'DELETE' }); done(); } catch (e) { setError((e as Error).message); }
  };
  const form = (
    <form className="editor" onSubmit={save}>
      <div className="fields">
        <Field label="Nama preset"><input required maxLength={120} value={p.name} onChange={(e) => set({ name: e.target.value })} /></Field>
        <Field label="Status"><select value={p.enabled ? '1' : '0'} onChange={(e) => set({ enabled: e.target.value === '1' })}><option value="0">Nonaktif</option><option value="1">Aktif</option></select></Field>
        <Field label="Mode"><select value={p.mode} onChange={(e) => set({ mode: e.target.value })}><option value="dry_run">Uji coba (hanya menghitung)</option><option value="apply">Jalankan</option></select></Field>
        <Field label="Wajib punya tag"><input value={p.require_tag} onChange={(e) => set({ require_tag: e.target.value })} /></Field>
        <Field label="Data model"><select value={p.data_model} onChange={(e) => set({ data_model: e.target.value })}><option value="">Semua</option><option value="tr098">TR-098</option><option value="tr181">TR-181</option></select></Field>
        <Field label="Produsen (pisahkan koma)"><input value={p.manufacturers} onChange={(e) => set({ manufacturers: e.target.value })} /></Field>
        <Field label="Hanya model"><input value={p.products} onChange={(e) => set({ products: e.target.value })} /></Field>
        <Field label="Kecuali model"><input value={p.skip_products} onChange={(e) => set({ skip_products: e.target.value })} /></Field>
      </div>
      <fieldset className="checks">
        <legend>Event pemicu (tanpa pilihan = semua)</legend>
        {codes.map((c) => <label key={c}><input type="checkbox" checked={events.includes(c)} onChange={(e) => set({ events: (e.target.checked ? [...events, c] : events.filter((x) => x !== c)).join(', ') })} />{c}</label>)}
      </fieldset>
      <h3>Aksi</h3>
      {p.actions.map((a, i) => (
        <div className="param two" key={i}>
          <select aria-label="Aksi" value={a.type} onChange={(e) => action(i, { type: e.target.value, ...(e.target.value === 'run_provision' ? { rule_id: rules[0]?.id } : e.target.value === 'run_workflow' ? { workflow: 'fh_acl_rules' } : {}) })}>{Object.entries(KIND).map(([k, v]) => <option key={k} value={k}>{v}</option>)}</select>
          {a.type === 'run_provision' ? <select aria-label="Aturan" value={a.rule_id ?? ''} onChange={(e) => action(i, { type: a.type, rule_id: Number(e.target.value) })}>{rules.map((r) => <option key={r.id} value={r.id}>{r.name}</option>)}</select>
            : a.type === 'run_workflow' ? <select aria-label="Workflow" value={a.workflow ?? ''} onChange={(e) => action(i, { type: a.type, workflow: e.target.value })}>{[...WORKFLOW].map(([k, v]) => <option key={k} value={k}>{v}</option>)}</select>
            : a.type.endsWith('_tag') ? <input aria-label="Tag" required placeholder="nama tag" value={a.tag ?? ''} onChange={(e) => action(i, { type: a.type, tag: e.target.value.toLowerCase() })} /> : <span />}
          <button type="button" className="btn icon" aria-label="Hapus aksi" disabled={p.actions.length < 2} onClick={() => set({ actions: p.actions.filter((_, j) => j !== i) })}><Trash2 size={16} /></button>
        </div>
      ))}
      {p.actions.length < 6 && <button type="button" className="btn small" onClick={() => set({ actions: [...p.actions, { type: 'refresh_params' }] })}><Plus size={14} />Aksi</button>}
      <div className="actions save">
        <button type="submit" className="btn primary">Simpan</button>
        <button type="button" className="btn" onClick={done}>Tutup</button>
        {preset && <button type="button" className="btn danger" onClick={remove}>Hapus</button>}
      </div>
      {error && <p className="msg bad" role="alert">{error}</p>}
    </form>
  );
  return preset ? form : <Card title="Preset baru">{form}</Card>;
}

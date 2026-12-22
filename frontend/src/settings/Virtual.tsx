import { useState, type FormEvent } from 'react';
import { Plus, Trash2 } from 'lucide-react';
import { api, useLoad } from '../api';
import { Card, Loading, useAsk } from '../ui';

type Item = { name: string; sources: string; fresh?: boolean };
type Data = { params: { name: string; sources: string[] }[] };
type Note = { text: string; tone: string } | null;

export default function Virtual() {
  const { data, error, reload } = useLoad(() => api<Data>('/settings/virtual-parameters'), []);
  const [note, setNote] = useState<Note>(null);
  return (
    <Card title="Parameter virtual">
      <p className="muted">Satu nama untuk beberapa path vendor, dipakai NBI. Satu sumber per baris, yang pertama terisi dipakai. <code>*</code> = nomor instans, <code>state:…</code> = nilai yang sudah dinormalkan, <code>sum:</code> = jumlahkan, <code>duration:</code> = detik jadi hari dan jam, <code>calc:</code> = hitungan bawaan (active_devices, ssid_active, pon_mode, serial).</p>
      {!data ? <Loading error={error} /> : <Form key={JSON.stringify(data)} data={data} saved={reload} setNote={setNote} />}
      {note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
    </Card>
  );
}

function Form({ data, saved, setNote }: { data: Data; saved: () => void; setNote: (n: Note) => void }) {
  const ask = useAsk();
  const [items, setItems] = useState<Item[]>(() => data.params.map((p) => ({ name: p.name, sources: p.sources.join('\n') })));
  const put = async (params: Data['params'] | null) => {
    try { await api('/settings/virtual-parameters', { method: 'PUT', body: { params } }); setNote({ text: 'Disimpan', tone: 'ok' }); saved(); } catch (e) { setNote({ text: (e as Error).message, tone: 'bad' }); }
  };
  const submit = (e: FormEvent) => { e.preventDefault(); put(items.map((i) => ({ name: i.name.trim(), sources: i.sources.split('\n').map((s) => s.trim()).filter(Boolean) }))); };
  const reset = async () => { if (await ask({ title: 'Kembalikan bawaan?', text: 'Parameter virtual buatan sendiri akan hilang.', ok: 'Kembalikan', danger: true })) put(null); };
  const set = (i: number, next: Partial<Item>) => setItems(items.map((x, j) => (j === i ? { ...x, ...next } : x)));
  return (
    <form className="editor" onSubmit={submit}>
      {items.map((item, i) => (
        <details className="vp" key={i} open={item.fresh}>
          <summary className="mono">{item.name || 'baru'}</summary>
          <div className="param two">
            <input aria-label="Nama parameter virtual" required maxLength={48} value={item.name} onChange={(e) => set(i, { name: e.target.value })} />
            <textarea className="mono" aria-label="Sumber" required rows={4} value={item.sources} onChange={(e) => set(i, { sources: e.target.value })} />
            <button type="button" className="btn icon" aria-label={'Hapus ' + item.name} onClick={() => setItems(items.filter((_, j) => j !== i))}><Trash2 size={16} /></button>
          </div>
        </details>
      ))}
      <div className="actions save">
        <button type="button" className="btn" onClick={() => setItems([...items, { name: '', sources: '', fresh: true }])}><Plus size={16} />Tambah</button>
        <button type="submit" className="btn primary">Simpan</button>
        <button type="button" className="btn" onClick={reset}>Kembalikan bawaan</button>
      </div>
    </form>
  );
}

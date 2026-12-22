import { useEffect, useRef, useState, type FormEvent } from 'react';
import { api } from '../api';
import { Field } from '../ui';
import type { Filters } from './filters';

/** Modem yang diubah: pilihan satu per satu, atau semua hasil saringan. */
export type Target = { title: string; count: number; devices?: string[]; filter?: Filters; tags: string[] };

export function TagDialog({ target, suggestions, close }: { target: Target; suggestions: string[]; close: (message?: string) => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [text, setText] = useState('');
  const [remove, setRemove] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => { if (!ref.current?.open) ref.current?.showModal(); }, []);
  const add = text.split(',').map((t) => t.trim()).filter(Boolean);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      const { devices, filter, count } = target;
      const r = await api<{ devices: number; full: number }>('/tags', { method: 'POST', body: { add, remove, devices, filter, expect: count } });
      close(`Tag ${r.devices} modem diubah.${r.full ? ` ${r.full} modem sudah punya 20 tag, jadi tidak semua tag masuk.` : ''}`);
    } catch (err) {
      setError((err as Error).message);
      setBusy(false);
    }
  };

  return (
    <dialog ref={ref} className="modal" aria-labelledby="tag-title" onCancel={(e) => { e.preventDefault(); close(); }}>
      <form onSubmit={submit}>
        <h2 id="tag-title">{target.title}</h2>
        <Field label="Tambah tag">
          <input list="tag-list" autoComplete="off" autoCapitalize="none" placeholder="mis. odp-12, prioritas" value={text} onChange={(e) => setText(e.target.value)} />
        </Field>
        <datalist id="tag-list">{suggestions.map((t) => <option key={t} value={t} />)}</datalist>
        {target.tags.length > 0 && (
          <fieldset className="checks flat">
            <legend>Hapus tag</legend>
            {target.tags.map((t) => (
              <label key={t}><input type="checkbox" checked={remove.includes(t)} onChange={(e) => setRemove(e.target.checked ? [...remove, t] : remove.filter((x) => x !== t))} />{t}</label>
            ))}
          </fieldset>
        )}
        <p className="muted">Pisahkan beberapa tag dengan koma. Preset dan aturan provision yang memakai tag ini ikut berlaku.</p>
        {error && <p className="msg bad" role="alert">{error}</p>}
        <div className="actions end">
          <button type="button" className="btn" onClick={() => close()}>Batal</button>
          <button type="submit" className="btn primary" disabled={busy || (!add.length && !remove.length)}>{busy ? 'Menyimpan…' : 'Simpan'}</button>
        </div>
      </form>
    </dialog>
  );
}

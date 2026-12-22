import { useRef, useState, type FormEvent } from 'react';
import { getToken } from '../api';
import { Card, Field } from '../ui';

type Result = { imported: number; existing: number; skipped: number; tag_failures: number };

export default function Import() {
  const file = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<{ text: string; tone: string } | null>(null);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const picked = file.current?.files?.[0];
    if (!picked) return;
    setBusy(true); setNote(null);
    try {
      const res = await fetch('/api/v1/import/genieacs', { method: 'POST', headers: { Authorization: 'Bearer ' + getToken(), 'Content-Type': 'application/json' }, body: picked });
      const body = await res.json().catch(() => null);
      if (!res.ok) throw new Error(body?.error || (res.status === 413 ? 'Berkas melebihi 64 MB' : 'HTTP ' + res.status));
      const r = body as Result;
      setNote({ tone: 'ok', text: `${r.imported} perangkat diimpor, ${r.existing} sudah ada, ${r.skipped} dilewati${r.tag_failures ? `, ${r.tag_failures} tag tidak valid` : ''}` });
    } catch (err) { setNote({ text: (err as Error).message, tone: 'bad' }); }
    setBusy(false);
  };
  return (
    <Card title="Impor dari GenieACS">
      <p className="muted">Ambil berkasnya di server GenieACS, lalu unggah di sini (maks 64 MB). Perangkat yang sudah ada tidak ditimpa. Preset dan provision GenieACS tidak ikut.</p>
      <p><code>curl http://127.0.0.1:7557/devices -o devices.json</code></p>
      <form className="formrow" onSubmit={submit}>
        <Field label="devices.json"><input type="file" accept=".json,application/json" required ref={file} /></Field>
        <button type="submit" className="btn" disabled={busy}>{busy ? 'Mengimpor…' : 'Impor'}</button>
      </form>
      {note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
    </Card>
  );
}

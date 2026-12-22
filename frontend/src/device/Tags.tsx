import { useState, type FormEvent } from 'react';
import { X } from 'lucide-react';
import { api, useLoad } from '../api';

export default function Tags({ deviceKey, canEdit }: { deviceKey: string; canEdit: boolean }) {
  const enc = encodeURIComponent(deviceKey);
  const { data, reload } = useLoad(() => api<{ tags: string[] }>(`/devices/${enc}/config`), [deviceKey]);
  const [text, setText] = useState('');
  const [error, setError] = useState('');
  if (!data) return null;
  const save = async (tags: string[]) => {
    try { await api(`/devices/${enc}/tags`, { method: 'PUT', body: { tags } }); setError(''); setText(''); reload(); } catch (e) { setError((e as Error).message); }
  };
  const add = (e: FormEvent) => { e.preventDefault(); if (text.trim()) save([...data.tags, text]); };
  return (
    <div className="tagrow">
      {data.tags.map((t) => (
        <span className="tag" key={t}>{t}{canEdit && <button type="button" className="ghost" aria-label={'Hapus tag ' + t} onClick={() => save(data.tags.filter((x) => x !== t))}><X size={12} /></button>}</span>
      ))}
      {canEdit && <form onSubmit={add}><input aria-label="Tambah tag" placeholder="Tambah tag" maxLength={32} value={text} onChange={(e) => setText(e.target.value)} /></form>}
      {error && <span className="msg bad" role="alert">{error}</span>}
    </div>
  );
}

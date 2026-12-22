import { useState, type FormEvent } from 'react';
import { api } from '../api';
import { Card, Field, useAsk } from '../ui';

export default function Cwmp({ user, changed }: { user: string | null; changed: () => void }) {
  const ask = useAsk();
  const [name, setName] = useState(user ?? '');
  const [password, setPassword] = useState('');
  const [note, setNote] = useState<{ text: string; tone: string } | null>(null);
  const dirty = name.trim() !== (user ?? '') || password !== '';
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!await ask({ title: 'Ganti akun modem?', text: 'Modem yang masih memakai akun lama akan ditolak sampai akunnya disamakan.', ok: 'Ganti', danger: true })) return;
    try {
      await api('/settings/cwmp', { method: 'PUT', body: { username: name.trim(), password } });
      setName(name.trim());
      setPassword('');
      setNote({ text: 'Akun modem disimpan dan langsung berlaku', tone: 'ok' });
      changed();
    } catch (err) { setNote({ text: (err as Error).message, tone: 'bad' }); }
  };
  return (
    <Card title="Akun modem (CWMP)">
      <p className="muted">Isi sama persis dengan Username ACS dan Password ACS di modem. Berlaku untuk semua modem.</p>
      <form className="formrow" onSubmit={submit}>
        <Field label="Username ACS"><input className="mono" required maxLength={64} autoComplete="off" value={name} onChange={(e) => setName(e.target.value)} /></Field>
        <Field label="Password ACS"><input type="password" maxLength={128} autoComplete="new-password" required={!user} placeholder={user ? 'kosongkan bila tidak diganti' : ''} value={password} onChange={(e) => setPassword(e.target.value)} /></Field>
        <button type="submit" className="btn primary" disabled={!dirty}>Simpan</button>
      </form>
      {note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
    </Card>
  );
}

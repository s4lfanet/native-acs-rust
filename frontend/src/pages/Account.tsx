import { useState, type FormEvent } from 'react';
import { api } from '../api';
import { Card, Field, PageHead } from '../ui';

export default function Account({ onChanged }: { onChanged: () => void }) {
  const [old, setOld] = useState('');
  const [next, setNext] = useState('');
  const [problem, setProblem] = useState('');
  const [busy, setBusy] = useState(false);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      await api('/auth/password', { method: 'POST', body: { old_password: old, new_password: next } });
      onChanged();
    } catch (err) { setProblem((err as Error).message); setBusy(false); }
  };
  return (
    <>
      <PageHead title="Akun saya" sub="Setelah sandi diganti, semua sesi akun ini berakhir" />
      <Card title="Ganti kata sandi" className="narrow">
        <form className="formrow" onSubmit={submit}>
          <Field label="Kata sandi lama"><input type="password" required autoComplete="current-password" value={old} onChange={(e) => setOld(e.target.value)} /></Field>
          <Field label="Kata sandi baru (min. 10)"><input type="password" required minLength={10} autoComplete="new-password" value={next} onChange={(e) => setNext(e.target.value)} /></Field>
          <button type="submit" className="btn primary" disabled={busy}>Ganti sandi</button>
        </form>
        {problem && <p className="msg bad" role="alert">{problem}</p>}
      </Card>
    </>
  );
}

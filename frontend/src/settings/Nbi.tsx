import { useState, type FormEvent } from 'react';
import NbiAllow from './NbiAllow';
import { api } from '../api';
import { Card, useAsk } from '../ui';

export default function Nbi({ enabled, revealable, changed }: { enabled: boolean; revealable: boolean; changed: () => void }) {
  const ask = useAsk();
  const [secret, setSecret] = useState('');
  const [error, setError] = useState('');
  const [asking, setAsking] = useState(false);
  const [password, setPassword] = useState('');
  const hide = () => { setSecret(''); setAsking(false); setPassword(''); setError(''); };
  const reveal = async (e: FormEvent) => {
    e.preventDefault();
    try {
      const r = await api<{ password: string }>('/settings/nbi/reveal', { method: 'POST', body: { password } });
      setSecret(r.password); setAsking(false); setError('');
    } catch (err) { setError((err as Error).message); }
    setPassword('');
  };
  const address = `${location.origin}/nbi`;
  const enable = async () => {
    if (enabled && !await ask({ title: 'Ganti kata sandi NBI?', text: 'Aplikasi yang memakai kata sandi lama akan ditolak.', ok: 'Ganti', danger: true })) return;
    try { setSecret((await api<{ password: string }>('/settings/nbi', { method: 'POST' })).password); setAsking(false); setPassword(''); setError(''); changed(); } catch (e) { setError((e as Error).message); }
  };
  const disable = async () => {
    if (!await ask({ title: 'Matikan NBI?', text: 'Salfanet Radius atau aplikasi lain tidak bisa mengakses ACS ini lagi.', ok: 'Matikan', danger: true })) return;
    try { await api('/settings/nbi', { method: 'DELETE' }); hide(); changed(); } catch (e) { setError((e as Error).message); }
  };
  return (
    <Card title="NBI (kompatibel GenieACS)">
      <p className="muted">Untuk Salfanet Radius atau aplikasi yang biasa bicara ke GenieACS. Status: <strong>{enabled ? 'aktif' : 'mati'}</strong>.</p>
      {enabled && <dl className="kv"><dt>Alamat NBI</dt><dd className="mono">{address}</dd><dt>Nama pengguna</dt><dd>bebas</dd></dl>}
      {enabled && (
        <div className="preview">
          Kata sandi (token):<br />
          <code style={{ overflowWrap: 'anywhere' }}>{secret || '••••••••••••••••'}</code>
          <div className="actions">
            {secret && <button type="button" className="btn" onClick={hide}>Sembunyikan</button>}
            {secret && navigator.clipboard && <button type="button" className="btn" onClick={() => navigator.clipboard.writeText(secret)}>Salin</button>}
            {!secret && revealable && !asking && <button type="button" className="btn" onClick={() => setAsking(true)}>Tampilkan</button>}
          </div>
        </div>
      )}
      {enabled && !secret && !revealable && <p className="muted">Kata sandi lama tidak bisa ditampilkan lagi. Tekan <strong>Ganti kata sandi</strong> sekali agar berikutnya bisa dilihat.</p>}
      {asking && !secret && (
        <form onSubmit={reveal} style={{ display: 'grid', gap: 'var(--s3)', margin: 'var(--s3) 0' }}>
          <label>Kata sandi login Anda<input type="password" autoComplete="current-password" autoFocus required value={password} onChange={e => setPassword(e.target.value)} /></label>
          <div className="actions">
            <button type="submit" className="btn">Lihat</button>
            <button type="button" className="btn" onClick={hide}>Batal</button>
          </div>
        </form>
      )}
      <div className="actions">
        <button type="button" className="btn" onClick={enable}>{enabled ? 'Ganti kata sandi' : 'Aktifkan NBI'}</button>
        {enabled && <button type="button" className="btn danger" onClick={disable}>Matikan</button>}
      </div>
      {error && <p className="msg bad" role="alert">{error}</p>}
      {enabled && <NbiAllow />}
    </Card>
  );
}

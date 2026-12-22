import { useState } from 'react';
import { api } from '../api';
import { Card, useAsk } from '../ui';

export default function Nbi({ enabled, changed }: { enabled: boolean; changed: () => void }) {
  const ask = useAsk();
  const [secret, setSecret] = useState('');
  const [error, setError] = useState('');
  const address = `${location.origin}/nbi`;
  const enable = async () => {
    if (enabled && !await ask({ title: 'Ganti kata sandi NBI?', text: 'Aplikasi yang memakai kata sandi lama akan ditolak.', ok: 'Ganti', danger: true })) return;
    try { setSecret((await api<{ password: string }>('/settings/nbi', { method: 'POST' })).password); setError(''); changed(); } catch (e) { setError((e as Error).message); }
  };
  const disable = async () => {
    if (!await ask({ title: 'Matikan NBI?', text: 'Salfanet Radius atau aplikasi lain tidak bisa mengakses ACS ini lagi.', ok: 'Matikan', danger: true })) return;
    try { await api('/settings/nbi', { method: 'DELETE' }); setSecret(''); setError(''); changed(); } catch (e) { setError((e as Error).message); }
  };
  return (
    <Card title="NBI (kompatibel GenieACS)">
      <p className="muted">Untuk Salfanet Radius atau aplikasi yang biasa bicara ke GenieACS. Status: <strong>{enabled ? 'aktif' : 'mati'}</strong>.</p>
      {enabled && <dl className="kv"><dt>Alamat NBI</dt><dd className="mono">{address}</dd><dt>Nama pengguna</dt><dd>bebas</dd></dl>}
      {secret && <p className="preview">Kata sandi (tampil sekali, salin sekarang):<br /><code>{secret}</code></p>}
      <div className="actions">
        <button type="button" className="btn" onClick={enable}>{enabled ? 'Ganti kata sandi' : 'Aktifkan NBI'}</button>
        {enabled && <button type="button" className="btn danger" onClick={disable}>Matikan</button>}
      </div>
      {error && <p className="msg bad" role="alert">{error}</p>}
    </Card>
  );
}

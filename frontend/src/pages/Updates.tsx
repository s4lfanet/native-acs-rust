import { useState } from 'react';
import { api, useLoad } from '../api';
import { Card, Loading, PageHead, useAsk } from '../ui';
import type { Status, Update } from '../types';

export default function Updates() {
  const ask = useAsk();
  const { data: u, error } = useLoad(() => api<Update>('/system/update'), []);
  const [note, setNote] = useState('');
  const [busy, setBusy] = useState(false);
  if (!u) return <Loading error={error} />;
  const wait = async () => {
    for (let i = 0; i < 90; i++) {
      await new Promise((r) => setTimeout(r, 2000));
      try { if ((await api<Status>('/status')).version !== u.current) return location.reload(); } catch { /* layanan sedang restart */ }
    }
    setNote('Versi belum berubah. Cek log layanan.');
  };
  const apply = async () => {
    if (!await ask({ title: `Perbarui ke ${u.latest}?`, text: 'Layanan restart singkat; modem mencoba lagi sendiri.', ok: 'Perbarui' })) return;
    setBusy(true);
    try { await api('/system/update', { method: 'POST' }); setNote('Memperbarui, halaman akan memuat ulang.'); wait(); } catch (e) { setNote((e as Error).message); setBusy(false); }
  };
  return (
    <>
      <PageHead title="Pembaruan" sub="Versi server ACS" />
      <Card title="Versi" className="narrow">
        <dl className="kv">
          <dt>Terpasang</dt><dd className="mono">{u.current}</dd>
          {u.latest && <><dt>Terbaru</dt><dd className="mono">{u.latest}</dd></>}
        </dl>
        {!u.enabled && <p>{u.message}</p>}
        {u.error && <p className="msg bad">Gagal memeriksa pembaruan: {u.error}</p>}
        {u.enabled && !u.error && (u.update_available ? <button type="button" className="btn primary" disabled={busy} onClick={apply}>Perbarui sekarang</button> : <p className="muted">Sudah versi terbaru.</p>)}
        {u.progress?.state === 'failed' && <p className="msg bad">Pembaruan terakhir gagal: {u.progress.message}</p>}
        {note && <p className="msg warn" role="status">{note}</p>}
      </Card>
    </>
  );
}

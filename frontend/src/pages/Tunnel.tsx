import { useEffect, useState, type FormEvent } from 'react';
import { api, useLoad } from '../api';
import { Badge, Card, Field, Loading, PageHead, useAsk } from '../ui';
import type { Tunnel as State } from '../types';

const LABEL: Record<State['state'], [string, string]> = {
  off: ['', 'Mati'], installing: ['stale', 'Mengunduh cloudflared'], connecting: ['stale', 'Menghubungkan'], connected: ['active', 'Terhubung'], error: ['offline', 'Gagal'],
};

export default function Tunnel() {
  const ask = useAsk();
  const { data, error } = useLoad(() => api<State>('/tunnel'), []);
  const [t, setT] = useState<State | null>(null);
  const [token, setToken] = useState('');
  const [problem, setProblem] = useState('');
  const [busy, setBusy] = useState(false);
  useEffect(() => { setT(data); }, [data]);
  // Status sambungan berubah sendiri; pantau selama tunnel aktif.
  useEffect(() => {
    if (!t?.enabled) return;
    const id = setInterval(() => { api<State>('/tunnel').then(setT, () => {}); }, 3000);
    return () => clearInterval(id);
  }, [t?.enabled]);
  if (!t) return <Loading error={error} />;

  const send = async (body: object) => {
    setBusy(true); setProblem('');
    try { setT(await api<State>('/tunnel', { method: 'POST', body })); setToken(''); } catch (e) { setProblem((e as Error).message); }
    setBusy(false);
  };
  const connect = (e: FormEvent) => { e.preventDefault(); send(token.trim() ? { token, enabled: true } : { enabled: true }); };
  const stop = async () => {
    if (await ask({ title: 'Putuskan tunnel?', text: 'Alamat publik berhenti bisa dibuka. Bila Anda sedang membuka halaman ini lewat alamat itu, sambungan Anda ikut putus.', ok: 'Putuskan' })) send({ enabled: false });
  };
  const forget = async () => {
    if (await ask({ title: 'Hapus token tunnel?', text: 'Tunnel dimatikan dan token dihapus dari server ini.', ok: 'Hapus' })) send({ remove_token: true });
  };
  const [tone, label] = LABEL[t.state];

  return (
    <>
      <PageHead title="Cloudflare Tunnel" sub="Buka web ACS dari luar tanpa IP publik dan tanpa membuka port" />
      <Card title="Sambungan" aside={<Badge kind={tone}>{label}</Badge>} className="narrow">
        {!t.key_ready && <p className="msg bad">Kunci enkripsi server belum diatur, jadi token tidak bisa disimpan.</p>}
        {t.state === 'connected' && <p>{t.connections} jalur tersambung ke Cloudflare.</p>}
        {t.message && <p className="msg bad" role="status">{t.message}</p>}
        <form className="formrow" onSubmit={connect}>
          <Field label={t.token_set ? 'Token tunnel (sudah tersimpan, isi untuk mengganti)' : 'Token tunnel'}>
            <input type="password" autoComplete="off" spellCheck={false} required={!t.token_set} value={token} onChange={(e) => setToken(e.target.value)} placeholder="eyJ…" />
          </Field>
          <button type="submit" className="btn primary" disabled={busy || !t.key_ready || (t.enabled && !token.trim())}>{t.enabled ? 'Ganti token' : 'Hubungkan'}</button>
        </form>
        {problem && <p className="msg bad" role="alert">{problem}</p>}
        {t.token_set && (
          <p className="actions">
            {t.enabled && <button type="button" className="btn" disabled={busy} onClick={stop}>Putuskan</button>}
            <button type="button" className="btn danger" disabled={busy} onClick={forget}>Hapus token</button>
          </p>
        )}
      </Card>
      <Card title="Cara menyiapkan" className="narrow">
        <ol className="howto">
          <li>Di dashboard Cloudflare, buka Networking, lalu Tunnels. Buat tunnel sampai muncul perintah pemasangan, dan biarkan halaman itu terbuka.</li>
          <li>Salin tokennya (boleh seluruh baris perintah yang ditampilkan) ke kolom di atas. Perintahnya tidak perlu dijalankan di server. Klik Hubungkan dan tunggu Terhubung; tombol Continue di Cloudflare baru aktif setelah itu.</li>
          <li>Pada tunnel itu, tambahkan route Published application dengan Service URL <span className="mono">http://localhost:{t.port}</span>.</li>
        </ol>
        <p className="muted">Yang dibuka hanya web dan API. Port CWMP untuk modem tidak ikut lewat tunnel ini.{!t.installed && ' Saat pertama dihubungkan, ACS mengunduh cloudflared dari GitHub Cloudflare dan memeriksa SHA-256-nya.'}</p>
      </Card>
      {t.log.length > 0 && <Card title="Log cloudflared"><pre className="tunlog">{t.log.join('\n')}</pre></Card>}
    </>
  );
}

import { useState, type FormEvent } from 'react';
import { Eye, EyeOff } from 'lucide-react';
import { api, setToken } from '../api';
import { Field } from '../ui';
import { Logo } from '../components/Shell';
import { ThemeMenu } from '../components/ThemeMenu';

export default function Login({ notice, onDone }: { notice: string; onDone: () => Promise<void> }) {
  const [useToken, setUseToken] = useState(false);
  const [user, setUser] = useState('');
  const [secret, setSecret] = useState('');
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError('');
    try {
      if (useToken) {
        setToken(secret.trim());
        await api('/status');
      } else {
        const r = await api<{ token: string }>('/auth/login', { method: 'POST', body: { username: user, password: secret } });
        setToken(r.token);
      }
      await onDone();
    } catch (err) {
      setToken('');
      // Mode terpadu (dipasang bersama NMS) tidak punya akun web; di sana tetap memakai token.
      if (!useToken && (err as Error).message.includes('mode mandiri')) { setUseToken(true); setSecret(''); }
      setError((err as Error).message);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="login">
      <section className="hero">
        <div className="brand"><Logo />Native ACS</div>
        <div>
          <h1>Semua modem pelanggan, terpantau dari satu layar</h1>
          <p>Server TR-069 untuk jaringan FTTH: lihat siapa yang masih melapor, ubah pengaturan, dan reboot tanpa datang ke lokasi.</p>
        </div>
        {/* jalur fiber: OLT, splitter, ONT */}
        <svg className="fiber" viewBox="0 0 360 150" aria-hidden="true">
          <path d="M44 75H128M160 75C210 75 215 20 300 20M160 75H300M160 75C210 75 215 130 300 130" />
          <rect x="4" y="55" width="40" height="40" rx="6" />
          <path className="split" d="M128 58L160 75L128 92Z" />
          {[20, 75, 130].map((y) => <g key={y}><rect x="300" y={y - 14} width="52" height="28" rx="5" /><circle cx="314" cy={y} r="3.5" className={y === 130 ? 'off' : 'on'} /></g>)}
          <text x="24" y="112">OLT</text><text x="144" y="112">Splitter</text>
        </svg>
      </section>
      <section className="pane">
        <ThemeMenu buttonClass="btn icon" />
        <form onSubmit={submit}>
          <h2>{useToken ? 'Masuk dengan token' : 'Masuk'}</h2>
          <p className="muted">{useToken ? 'Token ada di file konfigurasi server.' : 'Masukkan nama pengguna dan kata sandi.'}</p>
          {!useToken && <Field label="Nama pengguna"><input required autoComplete="username" value={user} onChange={(e) => setUser(e.target.value)} /></Field>}
          <Field label={useToken ? 'Token admin' : 'Kata sandi'}>
            <span className="reveal">
              <input type={show ? 'text' : 'password'} required autoComplete={useToken ? 'off' : 'current-password'} value={secret} onChange={(e) => setSecret(e.target.value)} />
              <button type="button" className="ghost" aria-label={show ? 'Sembunyikan' : 'Tampilkan'} onClick={() => setShow(!show)}>{show ? <EyeOff size={16} /> : <Eye size={16} />}</button>
            </span>
          </Field>
          {(error || notice) && <p className="msg bad" role="alert">{error || notice}</p>}
          <button type="submit" className="btn primary wide" disabled={busy}>{busy ? 'Memeriksa…' : 'Masuk'}</button>
        </form>
      </section>
    </div>
  );
}

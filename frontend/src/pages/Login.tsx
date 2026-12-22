import { useState, type FormEvent } from 'react';
import { Eye, EyeOff } from 'lucide-react';
import { api, setMachineToken, setToken } from '../api';
import { Field } from '../ui';
import { Logo } from '../components/Sidebar';
import { ThemeMenu } from '../components/ThemeMenu';

/** Jalur yang dikelola aplikasi ini: ACS, OLT, splitter, lalu ONT di rumah pelanggan. */
function Topology() {
  const homes = [60, 160, 260, 360];
  return (
    <svg className="topology" viewBox="0 0 560 420" aria-hidden="true">
      <path className="trunk" d="M84 210H168M232 210H308" />
      {homes.map((y) => <path key={y} d={`M340 210C400 210 390 ${y} 452 ${y}`} />)}
      <rect className="box" x="20" y="178" width="64" height="64" rx="8" />
      {[196, 210, 224].map((y) => <g key={y}><rect className="dim" x="32" y={y - 3} width="30" height="6" rx="2" /><circle className="lit" cx="71" cy={y} r="2.5" /></g>)}
      <rect className="box" x="168" y="188" width="64" height="44" rx="8" />
      {[180, 192, 204, 216].map((x) => <rect key={x} className="dim" x={x} y="205" width="7" height="10" rx="1.5" />)}
      <path className="box" d="M308 194L340 210L308 226Z" />
      {homes.map((y) => <g key={y}><rect className="box" x="452" y={y - 18} width="72" height="36" rx="7" /><circle className="lit" cx="468" cy={y} r="3" /><circle className="dim" cx="480" cy={y} r="3" /><circle className="dim" cx="492" cy={y} r="3" /></g>)}
      <text x="52" y="266">ACS</text><text x="200" y="256">OLT</text><text x="322" y="252">Splitter</text><text x="488" y="404">ONT</text>
      <text className="sub" x="126" y="198">TR-069</text>
    </svg>
  );
}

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
        setMachineToken(secret.trim());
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
      <section className="login-brand">
        <div className="brand"><Logo /><span>Native ACS</span></div>
        <Topology />
        <p>Server TR-069 untuk jaringan FTTH</p>
      </section>
      <section className="pane">
        <ThemeMenu buttonClass="btn icon" />
        <form onSubmit={submit}>
          <div className="brand"><Logo /><span>Native ACS</span></div>
          <h1>{useToken ? 'Masuk dengan token' : 'Masuk'}</h1>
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

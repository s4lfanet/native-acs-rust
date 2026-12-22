import { Field } from '../ui';

export type SetValues = { mode: string; url: string; role: string; username: string; password: string };
export const EMPTY_SET: SetValues = { mode: '', url: '', role: 'super', username: '', password: '' };

/** Isian yang dikirim ke server: hanya milik aksi yang dipilih, agar sisa isian aksi lain tidak ikut. */
export function setBody(action: string, v: SetValues) {
  if (action === 'uplink') return { mode: Number(v.mode) };
  if (action === 'acs_url') return { url: v.url, username: v.username, password: v.password };
  if (action === 'web_account') return { role: v.role, username: v.username, password: v.password };
  return undefined;
}

export function SetFields({ action, value: v, change }: { action: string; value: SetValues; change: (next: Partial<SetValues>) => void }) {
  if (action === 'uplink') {
    return (
      <>
        <Field label="Mode uplink"><select required value={v.mode} onChange={(e) => change({ mode: e.target.value })}><option value="">Pilih…</option><option value="1">GPON</option><option value="2">EPON</option><option value="4">Auto</option></select></Field>
        <p className="muted">Hanya modem Huawei. Berlaku setelah reboot; tombol reboot muncul di riwayat setelah mode tersimpan.</p>
      </>
    );
  }
  if (action === 'acs_url') {
    return (
      <>
        <Field label="URL ACS baru"><input className="mono" required inputMode="url" autoComplete="off" placeholder="http://10.0.0.1:7547/" value={v.url} onChange={(e) => change({ url: e.target.value })} /></Field>
        <Credentials value={v} change={change} user="Username ACS" pass="Password ACS" />
        <p className="muted">Akun yang dikosongkan tidak diubah di modem.</p>
      </>
    );
  }
  if (action === 'web_account') {
    return (
      <>
        <Field label="Akun"><select value={v.role} onChange={(e) => change({ role: e.target.value })}><option value="super">Super admin</option><option value="user">Pengguna biasa</option></select></Field>
        <Credentials value={v} change={change} user="Nama pengguna baru" pass="Kata sandi baru" />
        <p className="muted">Isi salah satu atau keduanya. Yang dikosongkan tidak diubah.</p>
      </>
    );
  }
  return null;
}

function Credentials({ value: v, change, user, pass }: { value: SetValues; change: (next: Partial<SetValues>) => void; user: string; pass: string }) {
  return (
    <>
      <Field label={user}><input className="mono" maxLength={64} autoComplete="off" value={v.username} onChange={(e) => change({ username: e.target.value })} /></Field>
      <Field label={pass}><input type="password" maxLength={128} autoComplete="new-password" value={v.password} onChange={(e) => change({ password: e.target.value })} /></Field>
    </>
  );
}

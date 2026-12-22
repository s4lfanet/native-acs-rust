import { useState, type FormEvent } from 'react';
import { api, useLoad } from '../api';
import { Badge, Card, Empty, Field, Loading, PageHead, Time, useAsk, useMe } from '../ui';
import type { Me, User } from '../types';

const ROLES: Me['role'][] = ['viewer', 'operator', 'admin'];

export default function Users() {
  const me = useMe();
  const ask = useAsk();
  const { data, error, reload } = useLoad(() => api<{ users: User[] }>('/users'), []);
  const [name, setName] = useState('');
  const [password, setPassword] = useState('');
  const [role, setRole] = useState<Me['role']>('viewer');
  const [problem, setProblem] = useState('');
  const act = async (fn: () => Promise<unknown>) => {
    try { await fn(); setProblem(''); reload(); return true; } catch (e) { setProblem((e as Error).message); return false; }
  };
  const create = async (e: FormEvent) => {
    e.preventDefault();
    if (await act(() => api('/users', { method: 'POST', body: { username: name.trim(), password, role } }))) { setName(''); setPassword(''); }
  };
  const patch = (u: User, body: object) => act(() => api('/users/' + u.id, { method: 'PATCH', body }));
  return (
    <>
      <PageHead title="Pengguna" sub="Admin: semua. Operator: tugas, reboot, antrean. Viewer: hanya melihat." />
      <Card title="Tambah pengguna">
        <form className="formrow" onSubmit={create}>
          <Field label="Nama pengguna"><input required autoComplete="off" value={name} onChange={(e) => setName(e.target.value)} /></Field>
          <Field label="Kata sandi (min. 10)"><input type="password" required minLength={10} autoComplete="new-password" value={password} onChange={(e) => setPassword(e.target.value)} /></Field>
          <Field label="Peran"><select value={role} onChange={(e) => setRole(e.target.value as Me['role'])}>{ROLES.map((r) => <option key={r}>{r}</option>)}</select></Field>
          <button type="submit" className="btn primary">Tambah pengguna</button>
        </form>
        {problem && <p className="msg bad" role="alert">{problem}</p>}
      </Card>
      {!data ? <Loading error={error} retry={reload} /> : (
        <Card flush>{data.users.length ? (
          <table className="table">
            <thead><tr><th>Pengguna</th><th>Peran</th><th>Status</th><th>Masuk terakhir</th><th /></tr></thead>
            <tbody>{data.users.map((u) => {
              const self = !me.machine_token && u.username === me.username;
              return (
                <tr key={u.id}>
                  <td data-label="Pengguna"><strong>{u.username}</strong></td>
                  <td data-label="Peran">
                    <select aria-label={'Peran ' + u.username} disabled={self} value={u.role} onChange={async (e) => {
                      const next = e.target.value;
                      if (await ask({ title: `Ubah peran ${u.username} menjadi ${next}?`, text: 'Semua sesinya berakhir.', ok: 'Ubah peran' })) patch(u, { role: next });
                    }}>{ROLES.map((r) => <option key={r}>{r}</option>)}</select>
                  </td>
                  <td data-label="Status"><Badge kind={u.active ? 'active' : 'offline'}>{u.active ? 'Aktif' : 'Nonaktif'}</Badge></td>
                  <td data-label="Masuk terakhir">{u.last_login_at ? <Time value={u.last_login_at} /> : 'Belum pernah'}</td>
                  <td className="end">
                    <button type="button" className="btn small" disabled={self} onClick={() => patch(u, { active: !u.active })}>{u.active ? 'Nonaktifkan' : 'Aktifkan'}</button>
                    <button type="button" className="btn small" onClick={async () => {
                      const next = await ask({ title: 'Ganti sandi ' + u.username, passwordLabel: 'Kata sandi baru (min. 10)', ok: 'Ganti sandi' });
                      if (next) patch(u, { password: next });
                    }}>Ganti sandi</button>
                    <button type="button" className="btn small danger" disabled={self} onClick={async () => {
                      if (await ask({ title: `Hapus pengguna ${u.username}?`, ok: 'Hapus', danger: true })) act(() => api('/users/' + u.id, { method: 'DELETE' }));
                    }}>Hapus</button>
                  </td>
                </tr>
              );
            })}</tbody>
          </table>
        ) : <Empty>Belum ada akun. Buat akun agar tidak perlu berbagi token admin.</Empty>}</Card>
      )}
    </>
  );
}

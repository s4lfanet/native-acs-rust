import { Link, useNavigate } from 'react-router-dom';
import { RotateCw } from 'lucide-react';
import { api, useLoad } from '../api';
import { Card, DeviceTable, Empty, Loading, PageHead, Stale, Time, clockTime } from '../ui';
import type { Device, Fault, Overview, Rejected, Status } from '../types';

const R = 70;
const LEN = 2 * Math.PI * R;

function Donut({ parts, total, active }: { parts: [string, number][]; total: number; active: number }) {
  let offset = 0;
  return (
    <div className="donut">
      <svg viewBox="0 0 168 168" aria-hidden="true">
        <circle className="track" cx="84" cy="84" r={R} />
        {parts.filter(([, n]) => n > 0).map(([tone, n]) => {
          const size = (n / total) * LEN;
          const circle = <circle key={tone} className={tone} cx="84" cy="84" r={R} strokeDasharray={`${size} ${LEN - size}`} strokeDashoffset={-offset} />;
          offset += size;
          return circle;
        })}
      </svg>
      <div><b>{total ? Math.round((active / total) * 100) : 0}%</b><span>modem aktif</span></div>
    </div>
  );
}

export default function Dashboard() {
  const navigate = useNavigate();
  const { data, error, at, reload } = useLoad(() => Promise.all([
    api<Status>('/status'), api<Overview>('/overview'),
    api<{ devices: Device[] }>('/devices?presence=offline&per_page=8'), api<{ devices: Device[] }>('/devices?presence=stale&per_page=8'),
    api<{ faults: Fault[]; total: number }>('/faults?per_page=5'),
    api<{ expected_user: string | null; rejected: Rejected[] }>('/cwmp/rejected'),
  ]), [], true);
  if (!data) return <Loading error={error} retry={reload} />;
  const [s, o, off, late, faults, cwmp] = data;
  const d = o.devices;
  const attention = [...off.devices, ...late.devices].slice(0, 8);
  const stats = [['up', 'Aktif', d.online, 'Lapor di bawah 2 jam', 'active'], ['late', 'Lama diam', d.stale, 'Terakhir lapor 2–24 jam', 'stale'], ['down', 'Offline', d.offline, 'Diam lebih dari 24 jam', 'offline']] as const;
  return (
    <>
      <PageHead title="Kondisi jaringan" sub={at ? 'Diperbarui pukul ' + clockTime(at) : undefined}>
        <button type="button" className="btn" onClick={reload}><RotateCw size={16} aria-hidden="true" />Muat ulang</button>
      </PageHead>
      <Stale error={error} at={at} retry={reload} />
      {d.total ? (
        <section className="health" aria-label="Kesehatan jaringan">
          <Donut parts={stats.map(([tone, , n]) => [tone, n])} total={d.total} active={d.online} />
          <div>
            <h2>{d.total} modem terdaftar</h2>
            <p>{d.online} melapor dalam 2 jam terakhir</p>
            <div className="health-stats">
              {stats.map(([tone, label, n, note, key]) => (
                <Link key={key} to={'/perangkat?status=' + key} className={tone}><span>{label}</span><b>{n}</b><small>{note}</small></Link>
              ))}
            </div>
          </div>
        </section>
      ) : <Card><Empty>Belum ada modem yang melapor. Arahkan URL ACS di modem ke server ini untuk mulai.</Empty></Card>}
      <nav className="summary-line" aria-label="Ringkasan operasional">
        <Link to="/tugas?status=queued"><b>{o.tasks.queued || 0}</b><span>tugas antre</span></Link>
        <Link to="/tugas?status=failed"><b className={o.tasks.failed ? 'bad' : ''}>{o.tasks.failed || 0}</b><span>tugas gagal</span></Link>
        <Link to="/gangguan"><b className={faults.total ? 'bad' : ''}>{faults.total}</b><span>gangguan tercatat</span></Link>
      </nav>
      {cwmp.rejected.length > 0 && (
        <Card title="Modem yang ditolak masuk" flush>
          <p className="pad">Akun ACS di modem harus memakai nama pengguna <b className="mono">{cwmp.expected_user}</b> dan kata sandi yang diatur di Pengaturan.</p>
          <ul className="feed">{cwmp.rejected.slice(0, 8).map((r) => (
            <li key={r.ip + "/" + r.username}><a><span className="mono">{r.ip}</span><small>{r.username === null ? 'tidak mengirim kata sandi' : 'mencoba sebagai "' + r.username + '"'} · {r.attempts}× · <Time value={new Date(r.last_seen * 1000).toISOString()} /></small></a></li>
          ))}</ul>
        </Card>
      )}
      <div className="split">
        <Card title="Perangkat perlu diperiksa" aside={<Link to="/perangkat">Semua perangkat</Link>} flush>
          <DeviceTable devices={attention} onOpen={(k) => navigate('/perangkat/' + encodeURIComponent(k))} empty={d.total ? 'Semua modem aktif.' : 'Belum ada modem.'} />
        </Card>
        <div className="stack">
          <Card title="Gangguan terbaru" aside={<Link to="/gangguan">Semua</Link>} flush>
            {faults.faults.length ? (
              <ul className="feed">{faults.faults.map((f) => (
                <li key={f.task_id}><Link to={'/perangkat/' + encodeURIComponent(f.device_key)}><span className="mono">{f.device_key}</span><small>{f.fault_string || f.rpc} · <Time value={f.finished_at} /></small></Link></li>
              ))}</ul>
            ) : <Empty>Tidak ada tugas yang gagal.</Empty>}
          </Card>
          <Card title="Layanan">
            <dl className="kv">
              <dt>Database</dt><dd>{s.database}</dd><dt>Skema</dt><dd>{s.schema}</dd>
              <dt>CWMP</dt><dd className="mono">{s.cwmp.enabled ? s.cwmp.bind : 'nonaktif'}</dd>
              <dt>Sesi aktif</dt><dd>{s.cwmp.active_sessions}</dd><dt>Menunggu enrolmen</dt><dd>{s.cwmp.pending_enrolment}</dd>
              <dt>Enkripsi rahasia</dt><dd>{s.task_queue.secret_encryption ? 'aktif' : 'belum aktif'}</dd>
            </dl>
          </Card>
        </div>
      </div>
    </>
  );
}

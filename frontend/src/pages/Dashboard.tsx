import { Link, useNavigate } from 'react-router-dom';
import { api, useLoad } from '../api';
import { Card, DeviceTable, Empty, Loading, PageHead, Time } from '../ui';
import type { Device, Fault, Overview, Status } from '../types';

export default function Dashboard() {
  const navigate = useNavigate();
  const { data, error } = useLoad(() => Promise.all([
    api<Status>('/status'), api<Overview>('/overview'),
    api<{ devices: Device[] }>('/devices?presence=offline&per_page=6'), api<{ devices: Device[] }>('/devices?presence=stale&per_page=6'),
    api<{ faults: Fault[] }>('/faults?per_page=5'),
  ]), [], true);
  if (!data) return <Loading error={error} />;
  const [s, o, off, late, faults] = data;
  const d = o.devices;
  const share = (n: number) => (d.total ? Math.round((n / d.total) * 100) : 0);
  const stats = [
    ['Aktif', d.online, `${share(d.online)}% · lapor di bawah 2 jam`, 'up', '/perangkat?status=active'],
    ['Lama diam', d.stale, 'Terakhir lapor 2–24 jam', 'late', '/perangkat?status=stale'],
    ['Offline', d.offline, 'Diam lebih dari 24 jam', 'down', '/perangkat?status=offline'],
    ['Tugas antre', o.tasks.queued || 0, `${o.tasks.failed || 0} gagal`, '', '/tugas?status=queued'],
  ] as const;
  return (
    <>
      <PageHead title="Ringkasan" sub={d.total ? `${d.online} dari ${d.total} modem melapor dalam 2 jam terakhir` : 'Belum ada modem yang melapor'} />
      <div className="stats">
        {stats.map(([label, n, note, tone, to]) => (
          <Link key={label} to={to} className={'stat ' + tone}><span>{label}</span><b>{n}</b><small>{note}</small></Link>
        ))}
      </div>
      <Card title="Kondisi armada" aside={<span className="muted">{d.total} modem</span>}>
        <div className="fleet">
          {([['up', d.online, 'active', 'Aktif'], ['late', d.stale, 'stale', 'Lama diam'], ['down', d.offline, 'offline', 'Offline']] as const).filter(([, n]) => n > 0).map(([tone, n, key, label]) => (
            <Link key={key} to={'/perangkat?status=' + key} className={tone} style={{ flexGrow: n }} aria-label={`${n} ${label}`} title={`${label}: ${n}`} />
          ))}
        </div>
      </Card>
      <div className="split">
        <Card title="Perlu dicek" aside={<Link to="/perangkat">Semua perangkat</Link>} flush>
          <DeviceTable devices={[...off.devices, ...late.devices].slice(0, 8)} onOpen={(k) => navigate('/perangkat/' + encodeURIComponent(k))} empty={d.total ? 'Semua modem aktif.' : 'Arahkan URL ACS di modem ke server ini untuk mulai.'} />
        </Card>
        <div>
          <Card title="Gangguan terbaru" flush>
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

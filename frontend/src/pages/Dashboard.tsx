import { Link, useNavigate } from 'react-router-dom';
import { api, useLoad } from '../api';
import { Badge, Card, DeviceMenu, DeviceTable, Empty, Loading, PageHead, PresenceBadge, Stale, Time, Updated, rowClick } from '../ui';
import { Distribution, type Slice } from '../components/Distribution';
import { rxTone, uptime } from '../reading';
import type { Device, Fault, Overview, Rejected, Status } from '../types';

const R = 70;
const LEN = 2 * Math.PI * R;
const GAP = 3;
const share = (n: number, total: number) => (total ? Math.round((n / total) * 100) : 0);
const path = (key: string) => '/perangkat/' + encodeURIComponent(key);

type Part = { tone: 'up' | 'late' | 'down'; label: string; n: number; note: string; key: string };

function Donut({ parts, total }: { parts: Part[]; total: number }) {
  const shown = parts.filter((p) => p.n > 0);
  const gap = shown.length > 1 ? GAP : 0;
  let offset = 0;
  return (
    <div className="donut">
      <svg viewBox="0 0 168 168" aria-hidden="true">
        <circle className="track" cx="84" cy="84" r={R} />
        {shown.map((p) => {
          const size = (p.n / total) * LEN;
          const line = Math.max(1, size - gap);
          const circle = <circle key={p.tone} className={p.tone} cx="84" cy="84" r={R} strokeDasharray={`${line} ${LEN - line}`} strokeDashoffset={-offset} />;
          offset += size;
          return circle;
        })}
      </svg>
      <div><b>{share(parts[0].n, total)}%</b><span>aktif</span></div>
    </div>
  );
}

const VENDOR_ROWS = 5;
function vendorSlices(vendors: Overview['vendors']): Slice[] {
  const rows = vendors.slice(0, VENDOR_ROWS).map((v) => ({ label: v.name || 'Tidak dilaporkan', n: v.count, to: '/perangkat?vendor=' + encodeURIComponent(v.name || '-') }));
  const rest = vendors.slice(VENDOR_ROWS).reduce((n, v) => n + v.count, 0);
  return rest ? [...rows, { label: 'Lainnya', n: rest }] : rows;
}

function opticalSlices({ strong, good, weak, critical }: Overview['optical'], total: number): Slice[] {
  return [
    { label: 'Kuat', note: 'di atas -20 dBm', n: strong, tone: 'up', to: '/perangkat?rx=strong' },
    { label: 'Baik', note: '-20 sampai -25 dBm', n: good, tone: 'up', to: '/perangkat?rx=good' },
    { label: 'Lemah', note: '-25 sampai -27 dBm', n: weak, tone: 'late', to: '/perangkat?rx=weak' },
    { label: 'Kritis', note: 'di bawah -27 dBm', n: critical, tone: 'down', to: '/perangkat?rx=critical' },
    { label: 'Belum terbaca', n: Math.max(0, total - strong - good - weak - critical), tone: 'none', to: '/perangkat?rx=none' },
  ];
}

function Attention({ devices, empty }: { devices: Device[]; empty: string }) {
  const navigate = useNavigate();
  const open = (key: string) => navigate(path(key));
  if (!devices.length) return <Empty>{empty}</Empty>;
  return (
    <table className="table devices">
      <thead><tr><th>Perangkat</th><th>Alamat IP</th><th>Tag</th><th>Status</th><th>Inform terakhir</th><th><span className="sr-only">Aksi</span></th></tr></thead>
      <tbody>{devices.map((d) => (
        <tr key={d.id} className="clickable" onClick={rowClick(() => open(d.device_key))}>
          <td className="c-serial"><Link className="link mono" to={path(d.device_key)}>{d.serial_number}</Link><small>{[d.manufacturer, d.model_name || d.product_class].filter(Boolean).join(' ') || '-'}</small></td>
          <td className="c-ip mono">{d.last_ip || '-'}</td>
          <td className="c-tag">{d.tags?.join(', ')}</td>
          <td className="c-status"><PresenceBadge value={d.presence} /></td>
          <td className="c-seen"><Time value={d.last_inform_at} /></td>
          <td className="c-menu end"><DeviceMenu device={d} onOpen={open} /></td>
        </tr>
      ))}</tbody>
    </table>
  );
}

export default function Dashboard() {
  const navigate = useNavigate();
  const { data, error, at, reload } = useLoad(() => Promise.all([
    api<Status>('/status'), api<Overview>('/overview'),
    api<{ devices: Device[] }>('/devices?presence=offline&per_page=8'), api<{ devices: Device[] }>('/devices?presence=stale&per_page=8'),
    api<{ faults: Fault[]; total: number }>('/faults?per_page=5'),
    api<{ expected_user: string | null; rejected: Rejected[] }>('/cwmp/rejected'),
    api<{ devices: Device[] }>('/devices?sort=inform&per_page=4'), api<{ devices: Device[] }>('/devices?sort=rx&per_page=6'),
  ]), [], true);
  if (!data) return <Loading error={error} retry={reload} />;
  const [s, o, off, late, faults, cwmp, recent, rx] = data;
  const weakest = rx.devices.filter((r) => { const v = r.summary?.['optical.rx_power']; return v !== undefined && rxTone(Number(v)) !== 'ok'; });
  const d = o.devices;
  const attention = [...off.devices, ...late.devices].slice(0, 8);
  const parts: Part[] = [
    { tone: 'up', label: 'Aktif', n: d.online, note: 'Inform kurang dari 2 jam lalu', key: 'active' },
    { tone: 'late', label: 'Terlambat', n: d.stale, note: 'Inform 2 sampai 24 jam lalu', key: 'stale' },
    { tone: 'down', label: 'Offline', n: d.offline, note: 'Tidak ada Inform lebih dari 24 jam', key: 'offline' },
  ];
  return (
    <>
      <PageHead title="Dashboard" sub={<Updated at={at} />} />
      <Stale error={error} at={at} retry={reload} />
      <nav className="stats" aria-label="Jumlah perangkat">
        <Link to="/perangkat" className="stat"><span>Total perangkat</span><b>{d.total}</b><small>terdaftar di server</small></Link>
        {parts.map((p) => <Link key={p.key} to={'/perangkat?status=' + p.key} className="stat"><span><i className={'dot ' + p.tone} aria-hidden="true" />{p.label}</span><b>{p.n}</b><small>{share(p.n, d.total)}% dari total</small></Link>)}
      </nav>
      {cwmp.rejected.length > 0 && (
        <Card title="Modem yang ditolak masuk" flush>
          <p className="pad">Akun ACS di modem harus memakai nama pengguna <b className="mono">{cwmp.expected_user}</b> dan kata sandi yang diatur di Pengaturan.</p>
          <ul className="feed">{cwmp.rejected.slice(0, 8).map((r) => (
            <li key={r.ip + '/' + r.username}><a><span className="mono">{r.ip}</span><small>{r.username === null ? 'tidak mengirim kata sandi' : 'mencoba sebagai "' + r.username + '"'}, {r.attempts} kali, <Time value={new Date(r.last_seen * 1000).toISOString()} /></small></a></li>
          ))}</ul>
        </Card>
      )}
      <div className="split even">
        <Card title="Distribusi status">
          {d.total ? (
            <div className="health">
              <Donut parts={parts} total={d.total} />
              <ul className="legend">{parts.map((p) => <li key={p.key}><i className={'dot ' + p.tone} aria-hidden="true" /><span>{p.label}</span><b>{p.n}</b><small>{p.note}</small></li>)}</ul>
            </div>
          ) : <Empty>Belum ada modem yang melapor. Arahkan URL ACS di modem ke server ini untuk mulai.</Empty>}
        </Card>
        <Card title="Aktivitas" flush>
          <nav className="counts" aria-label="Tugas dan gangguan">
            <Link to="/tugas?status=queued"><b>{o.tasks.queued || 0}</b><span>tugas antre{o.waiting_devices ? `, ${o.waiting_devices} modem` : ''}</span></Link>
            <Link to="/tugas?status=failed"><b className={o.tasks.failed ? 'bad' : ''}>{o.tasks.failed || 0}</b><span>tugas gagal</span></Link>
            <Link to="/gangguan"><b className={faults.total ? 'bad' : ''}>{faults.total}</b><span>gangguan tercatat</span></Link>
          </nav>
          <h3 className="subhead">Inform terbaru</h3>
          {recent.devices.length ? (
            <ul className="feed">{recent.devices.map((r) => <li key={r.id}><Link className="pair" to={path(r.device_key)}><span className="mono">{r.serial_number}</span><small><Time value={r.last_inform_at} /></small></Link></li>)}</ul>
          ) : <Empty>Belum ada Inform.</Empty>}
        </Card>
      </div>
      {d.total > 0 && (
        <div className="split even">
          <Card title="Redaman terima (RX)"><Distribution items={opticalSlices(o.optical, d.total)} total={d.total} /></Card>
          <Card title="Produsen"><Distribution items={vendorSlices(o.vendors)} total={d.total} /></Card>
        </div>
      )}
      {weakest.length > 0 && (
        <Card title="Redaman terlemah" aside={<Link to="/perangkat?sort=rx">Urut redaman</Link>} flush>
          <DeviceTable devices={weakest} onOpen={(key) => navigate(path(key))} empty="" />
        </Card>
      )}
      <Card title="Perangkat perlu diperiksa" aside={<Link to="/perangkat">Semua perangkat</Link>} flush>
        <Attention devices={attention} empty={d.total ? 'Semua modem aktif.' : 'Belum ada modem.'} />
      </Card>
      <div className="split">
        <Card title="Gangguan terbaru" aside={<Link to="/gangguan">Semua gangguan</Link>} flush>
          {faults.faults.length ? (
            <ul className="feed">{faults.faults.map((f) => (
              <li key={f.task_id}><Link to={path(f.device_key)}><span className="mono">{f.device_key}</span><small>{f.fault_string || f.rpc}, <Time value={f.finished_at} /></small></Link></li>
            ))}</ul>
          ) : <Empty>Tidak ada tugas yang gagal.</Empty>}
        </Card>
        <Card title="Layanan">
          <dl className="kv">
            <dt>Berjalan selama</dt><dd>{uptime(s.uptime_seconds)}</dd>
            <dt>Database</dt><dd>{s.database}</dd><dt>Skema</dt><dd>{s.schema}</dd>
            <dt>CWMP</dt><dd className="mono">{s.cwmp.enabled ? s.cwmp.bind : 'nonaktif'}</dd>
            <dt>Sesi aktif</dt><dd>{s.cwmp.active_sessions}</dd><dt>Menunggu enrolmen</dt><dd>{s.cwmp.pending_enrolment}</dd>
            <dt>Enkripsi rahasia</dt><dd><Badge kind={s.task_queue.secret_encryption ? 'active' : 'stale'}>{s.task_queue.secret_encryption ? 'aktif' : 'belum aktif'}</Badge></dd>
          </dl>
        </Card>
      </div>
    </>
  );
}

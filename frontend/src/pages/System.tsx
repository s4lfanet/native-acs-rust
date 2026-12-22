import { Link } from 'react-router-dom';
import { api, useLoad } from '../api';
import { Badge, Card, Empty, Loading, PageHead, STATUS, Stale, Time, Updated } from '../ui';
import { uptime } from '../reading';
import type { Task } from '../types';

/** `total` kosong bila batas container tidak terbaca dari dalam; `server` lalu berisi kapasitas server fisik. */
type Usage = { total: number | null; used: number; server?: number | null } | null;
type Job = { name: string; label: string; every_secs: number; runs: number; failures: number; last_run: number; last_ms: number; ok: boolean; message: string };
type Info = {
  host: { container: boolean; hostname: string | null; kernel: string | null; uptime_secs: number | null; cpu_cores: number | null; cpu_percent: number | null; load: number[]; memory: Usage; swap: Usage; disk: (Usage & { path: string }) | null };
  process: { pid: number; version: string; uptime_secs: number; cpu_percent: number | null; rss: number | null; threads: number | null; open_files: number | null };
  database: { engine: string; size: number | null };
  jobs: Job[];
};

function size(n: number | null | undefined) {
  if (n == null) return '-';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0;
  while (n >= 1024 && i < units.length - 1) { n /= 1024; i++; }
  return n.toFixed(i ? 1 : 0) + ' ' + units[i];
}
const percent = (n: number | null | undefined) => (n == null ? '-' : n.toLocaleString('id-ID') + '%');
const every = (s: number) => (s >= 3600 ? `${s / 3600} jam` : s >= 60 ? `${s / 60} menit` : `${s} detik`);
const share = (u: Usage) => (u && u.total ? Math.round((u.used / u.total) * 1000) / 10 : null);

function UsageGauge({ label, usage }: { label: string; usage: Usage }) {
  if (usage && usage.total == null) {
    if (!usage.used) return <Gauge label={label} value={0} note="tidak dipakai" />;
    const server = { used: usage.used, total: usage.server ?? null };
    return <Gauge label={label} value={share(server)} note={server.total ? `${size(usage.used)} dari ${size(server.total)} milik server fisik` : size(usage.used)} />;
  }
  return <Gauge label={label} value={share(usage)} note={usage?.total ? `${size(usage.used)} dari ${size(usage.total)}` : 'tidak ada'} />;
}

function Gauge({ label, value, note }: { label: string; value: number | null; note: string }) {
  return (
    <div>
      <dt>{label}</dt>
      <dd>{percent(value)}{value != null && <meter min={0} max={100} high={90} low={75} optimum={0} value={value} aria-label={label} />}<small>{note}</small></dd>
    </div>
  );
}

export default function System() {
  const { data, error, at, reload } = useLoad(() => Promise.all([api<Info>('/system/info'), api<{ tasks: Task[] }>('/tasks?limit=100')]), [], true);
  if (!data) return <Loading error={error} retry={reload} />;
  const [{ host, process, database, jobs }, { tasks }] = data;
  const automatic = tasks.filter((t) => t.created_by?.startsWith('acs-')).slice(0, 10);
  return (
    <>
      <PageHead title="Informasi sistem" sub={<Updated at={at} />} />
      <Stale error={error} at={at} retry={reload} />
      <Card title={host.container ? 'Container' : 'Server'}>
        {host.container && <p className="muted">Hanya pemakaian container ini, tidak termasuk server fisik dan VM lain.{host.memory && host.memory.total == null && ' Batas RAM container tidak terbaca dari dalam, jadi dibandingkan dengan RAM server fisik.'}</p>}
        <dl className="facts">
          <Gauge label="CPU" value={host.cpu_percent} note={[host.cpu_cores && host.cpu_cores + ' core', host.load.length && 'load ' + host.load.join(' / ')].filter(Boolean).join(', ')} />
          <UsageGauge label="RAM" usage={host.memory} />
          <UsageGauge label="Disk" usage={host.disk} />
          <UsageGauge label="Swap" usage={host.swap} />
          <div><dt>Host</dt><dd>{host.hostname || '-'}<small>{host.kernel && 'kernel ' + host.kernel}</small></dd></div>
          <div><dt>{host.container ? 'Container menyala' : 'Server menyala'}</dt><dd>{host.uptime_secs == null ? '-' : uptime(String(host.uptime_secs))}</dd></div>
        </dl>
      </Card>
      <Card title="Layanan ACS">
        <dl className="facts">
          <div><dt>Versi</dt><dd>{process.version}<small>PID {process.pid}</small></dd></div>
          <div><dt>Berjalan sejak dimulai</dt><dd>{uptime(String(process.uptime_secs))}</dd></div>
          <div><dt>CPU proses</dt><dd>{percent(process.cpu_percent)}<small>dari seluruh core</small></dd></div>
          <div><dt>RAM proses</dt><dd>{size(process.rss)}</dd></div>
          <div><dt>Thread / berkas terbuka</dt><dd>{process.threads ?? '-'} / {process.open_files ?? '-'}</dd></div>
          <div><dt>Database</dt><dd>{size(database.size)}<small>{database.engine}</small></dd></div>
        </dl>
      </Card>
      <Card title="Pekerjaan terjadwal" flush>
        {jobs.length ? (
          <table className="table">
            <thead><tr><th>Pekerjaan</th><th>Selang</th><th>Terakhir jalan</th><th>Lama</th><th>Jalan / gagal</th><th>Hasil terakhir</th></tr></thead>
            <tbody>{jobs.map((j) => (
              <tr key={j.name}>
                <td data-label="Pekerjaan">{j.label}</td>
                <td data-label="Selang">{every(j.every_secs)}</td>
                <td data-label="Terakhir jalan"><Time value={new Date(j.last_run * 1000).toISOString()} /></td>
                <td data-label="Lama">{j.last_ms} ms</td>
                <td data-label="Jalan / gagal">{j.runs} / {j.failures}</td>
                <td data-label="Hasil terakhir"><span><Badge kind={j.ok ? 'completed' : 'failed'}>{j.ok ? 'OK' : 'Gagal'}</Badge> {j.message}</span></td>
              </tr>
            ))}</tbody>
          </table>
        ) : <Empty>Belum ada pekerjaan yang berjalan sejak layanan dimulai.</Empty>}
      </Card>
      <Card title="Tugas otomatis terbaru" aside={<Link to="/tugas">Semua tugas</Link>} flush>
        {automatic.length ? (
          <ul className="feed">{automatic.map((t) => (
            <li key={t.id}><Link to={'/perangkat/' + encodeURIComponent(t.device_key)}><span className="mono">{t.device_key}</span><small>#{t.id} {t.rpc}, {t.created_by}, {(STATUS[t.status] || t.status).toLowerCase()}, <Time value={t.created_at} /></small></Link></li>
          ))}</ul>
        ) : <Empty>Belum ada tugas otomatis.</Empty>}
      </Card>
    </>
  );
}

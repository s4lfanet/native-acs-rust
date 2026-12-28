import { rxTone, uptime, webUrl } from './reading';
import { createContext, useContext, useEffect, useRef, useState, type FormEvent, type MouseEvent, type ReactNode } from 'react';
import { Link } from 'react-router-dom';
import { ChevronLeft, ChevronRight, MoreHorizontal, type LucideIcon } from 'lucide-react';
import { ago, exact } from './api';
import { Menu } from './components/Menu';
import { copyText } from './components/Copy';
import type { Device, Me, Presence } from './types';

export const MeContext = createContext<Me>({ username: '', role: 'viewer' });
export const useMe = () => useContext(MeContext);

export const PRESENCE: Record<Presence, string> = { active: 'Aktif', stale: 'Terlambat', offline: 'Offline' };
export const STATUS: Record<string, string> = { queued: 'Antre', running: 'Berjalan', waiting_transfer: 'Menunggu transfer', completed: 'Selesai', failed: 'Gagal', unknown: 'Tidak pasti', cancelled: 'Dibatalkan', expired: 'Kedaluwarsa' };
const TONE: Record<string, string> = { active: 'up', completed: 'up', stale: 'late', queued: 'late', running: 'info', waiting_transfer: 'info', offline: 'down', failed: 'down', unknown: 'down' };

export const Badge = ({ kind, children }: { kind: string; children: ReactNode }) => <span className={'badge ' + (TONE[kind] || '')}>{children}</span>;
export const PresenceBadge = ({ value }: { value: Presence }) => <Badge kind={value}>{PRESENCE[value] || '-'}</Badge>;
const PROBE: Record<string, string> = {
  sent: 'menerima panggilan, menunggu Inform', unreachable: 'tidak menjawab panggilan', auth_failed: 'menolak akun panggilan',
  cred_unknown: 'akun panggilan belum diketahui', blocked: 'alamat panggilan diblokir', http_error: 'membalas panggilan dengan error',
};
const every = (secs: number) => secs >= 3600 ? `${Math.round(secs / 3600)} jam` : secs >= 60 ? `${Math.round(secs / 60)} menit` : `${secs} detik`;
/** Mengapa modem tidak Aktif: jadwal lapornya dan hasil panggilan terakhir. */
export function presenceNote(d: Device): string {
  if (d.presence === 'active') return '';
  return [d.inform_interval ? 'jadwal lapor tiap ' + every(d.inform_interval) : '', (d.probe && PROBE[d.probe.status]) || ''].filter(Boolean).join(', ');
}
export const Time = ({ value }: { value: string | null }) => <time title={exact(value)}>{ago(value)}</time>;
export const Field = ({ label, children }: { label: string; children: ReactNode }) => <label className="field"><span>{label}</span>{children}</label>;

/** Ikon halaman aktif, diisi oleh Shell dari menu. */
export const PageIcon = createContext<LucideIcon | null>(null);
export function PageHead({ title, sub, children }: { title: ReactNode; sub?: ReactNode; children?: ReactNode }) {
  const Icon = useContext(PageIcon);
  return <header className="pagehead">{Icon && <span className="pageicon"><Icon size={22} strokeWidth={1.75} aria-hidden="true" /></span>}<div><h1>{title}</h1>{sub && <p>{sub}</p>}</div>{children}</header>;
}
export const Card = ({ title, aside, children, flush, className }: { title?: ReactNode; aside?: ReactNode; children: ReactNode; flush?: boolean; className?: string }) => (
  <section className={'panel' + (flush ? ' flush' : '') + (className ? ' ' + className : '')}>
    {(title || aside) && <div className="panelhead"><h2>{title}</h2>{aside}</div>}
    {children}
  </section>
);
export function Long({ text }: { text: string }) {
  return text.length > 80 ? <details><summary>{text.slice(0, 70)}…</summary>{text}</details> : <>{text}</>;
}
export const Denied = () => <Card><Empty>Halaman ini hanya untuk admin. Masuk dengan akun admin, atau minta admin mengubah peran Anda.</Empty></Card>;
export const Updated = ({ at }: { at: Date | null }) => (at ? <span className="only-phone">Diperbarui {clockTime(at)}</span> : null);
export const Empty = ({ children }: { children: ReactNode }) => <div className="empty">{children}</div>;
export function Loading({ error, retry }: { error: string; retry?: () => void }) {
  if (error) return <div className="empty bad" role="alert">{error}{retry && <><br /><button type="button" className="btn" onClick={retry}>Coba lagi</button></>}</div>;
  return <div className="skeleton" role="status"><span className="sr-only">Memuat…</span><i /><i /><i /><i /></div>;
}
/** Penyegaran latar gagal: data lama tetap tampil beserta waktunya. */
export function Stale({ error, at, retry }: { error: string; at: Date | null; retry: () => void }) {
  if (!error) return null;
  return (
    <div className="banner bad" role="alert">
      <span>Gagal memperbarui: {error}.{at && ` Menampilkan data pukul ${clockTime(at)}.`}</span>
      <button type="button" className="btn small" onClick={retry}>Coba lagi</button>
    </div>
  );
}
export const clockTime = (d: Date) => d.toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit', second: '2-digit' });

export const DeviceMenu = ({ device: d, onOpen, onTag, onRemove }: { device: Device; onOpen: (key: string) => void; onTag?: (d: Device) => void; onRemove?: (d: Device) => void }) => {
  const web = webUrl(d.summary?.['wan.ip'], d.manufacturer) ?? webUrl(d.tr069_ip ?? d.last_ip, d.manufacturer);
  return <Menu buttonClass="btn icon small" ariaLabel={'Aksi untuk ' + d.serial_number} label={<MoreHorizontal size={16} aria-hidden="true" />}>
    <button type="button" onClick={() => onOpen(d.device_key)}>Buka detail</button>
    {web && <a href={web} target="_blank" rel="noopener noreferrer">Buka web modem</a>}
    {onTag && <button type="button" onClick={() => onTag(d)}>Atur tag</button>}
    <button type="button" onClick={() => copyText(d.serial_number, 'Serial')}>Salin serial</button>
    {(d.tr069_ip ?? d.last_ip) && <button type="button" onClick={() => copyText((d.tr069_ip ?? d.last_ip)!, 'Alamat IP')}>Salin alamat IP</button>}
    {d.mac_address && <button type="button" onClick={() => copyText(d.mac_address!, 'MAC')}>Salin MAC</button>}
    {onRemove && <button type="button" className="risky" onClick={() => onRemove(d)}>Hapus dari ACS</button>}
  </Menu>;
};
/** Klik di mana pun pada baris membuka detail, kecuali di tautan, tombol, atau menu. */
export const rowClick = (open: () => void) => (e: MouseEvent) => { if (!(e.target as HTMLElement).closest('a,button,label,.menu-list')) open(); };

type Pick = { has: (key: string) => boolean; toggle: (d: Device, on: boolean) => void };
export function DeviceTable({ devices, onOpen, onTag, onRemove, pick, empty }: { devices: Device[]; onOpen: (key: string) => void; onTag?: (d: Device) => void; onRemove?: (d: Device) => void; pick?: Pick; empty: string }) {
  if (!devices.length) return <Empty>{empty}</Empty>;
  return (
    <table className={'table devices sticky' + (pick ? ' pickable' : '')}>
      <thead><tr><th>Perangkat</th><th>PPPoE / IP</th><th>Redaman</th><th className="c-wifi">WiFi</th><th className="c-up">Menyala</th><th>Inform terakhir</th><th>Status</th><th><span className="sr-only">Aksi</span></th></tr></thead>
      <tbody>
        {devices.map((d) => {
          const to = '/perangkat/' + encodeURIComponent(d.device_key);
          const s = d.summary ?? {};
          const rx = s['optical.rx_power'], temp = s['optical.temperature'];
          const ssid = [s['wifi.ssid_24'], s['wifi.ssid_5']].filter(Boolean).join(' / ');
          const clients = [s['wifi.clients_24'], s['wifi.clients_5']].filter((v) => v !== undefined);
          return (
            <tr key={d.id} className="clickable" onClick={rowClick(() => onOpen(d.device_key))}>
              <td className="c-serial">
                {pick && <label className="pick"><input type="checkbox" aria-label={'Pilih ' + d.serial_number} checked={pick.has(d.device_key)} onChange={(e) => pick.toggle(d, e.target.checked)} /></label>}
                <Link className="link mono" to={to} onClick={(e) => { e.preventDefault(); onOpen(d.device_key); }}>{d.serial_number}</Link>
                <small>{[d.manufacturer, d.model_name || d.product_class].filter(Boolean).join(' ') || '-'}{d.software_version ? ', ' + d.software_version : ''}</small>
                {!!d.tags?.length && <small>{d.tags.join(', ')}</small>}
              </td>
              <td className="c-ip">
                <span>{s['wan.pppoe_username'] || '-'}</span>
                <small className="mono">{s['wan.ip'] || d.tr069_ip || d.last_ip || '-'}</small>
                {d.presence !== 'active' && !!s['wan.pppoe_username'] && <small>data terakhir</small>}
              </td>
              <td className="c-rx">
                <span className={rx === undefined ? '' : 'tone-' + rxTone(Number(rx))}>{rx === undefined ? '-' : rx + ' dBm'}</span>
                {temp !== undefined && <small>{temp} °C</small>}
              </td>
              <td className="c-wifi">
                <span>{ssid || '-'}</span>
                {clients.length > 0 && <small>{clients.reduce((n, v) => n + Number(v), 0)} klien</small>}
              </td>
              <td className="c-up">{s['device.uptime'] ? uptime(s['device.uptime']) : '-'}</td>
              <td className="c-seen"><Time value={d.last_inform_at} /></td>
              <td className="c-status"><PresenceBadge value={d.presence} />{presenceNote(d) && <small>{presenceNote(d)}</small>}{!!d.pending_tasks && <small>{d.pending_tasks} tugas antre</small>}</td>
              <td className="c-menu end">
                <DeviceMenu device={d} onOpen={onOpen} onTag={onTag} onRemove={onRemove} />
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

export function Pager({ page, total, per, go, sizes, resize }: { page: number; total: number; per: number; go: (page: number) => void; sizes?: number[]; resize?: (per: number) => void }) {
  const pages = Math.max(1, Math.ceil(total / per));
  return (
    <div className="pager">
      {sizes && resize && (
        <label className="per-page">Tampilkan
          <select value={per} onChange={(e) => resize(Number(e.target.value))}>{sizes.map((n) => <option key={n} value={n}>{n}</option>)}</select>
        </label>
      )}
      <span>{total ? `${(page - 1) * per + 1}–${Math.min(page * per, total)} dari ${total}` : '0 data'}</span>
      <button type="button" className="btn icon" aria-label="Sebelumnya" disabled={page <= 1} onClick={() => go(page - 1)}><ChevronLeft size={16} /></button>
      <button type="button" className="btn icon" aria-label="Berikutnya" disabled={page >= pages} onClick={() => go(page + 1)}><ChevronRight size={16} /></button>
    </div>
  );
}

/* Dialog pengganti confirm()/prompt(): kata sandi tidak pernah tampil terang. */
type Ask = { title: string; text?: string; ok?: string; danger?: boolean; passwordLabel?: string; /** Kata yang harus diketik persis. */ word?: string };
const AskContext = createContext<(a: Ask) => Promise<string | null>>(async () => null);
export const useAsk = () => useContext(AskContext);

export function AskProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState<(Ask & { resolve: (v: string | null) => void }) | null>(null);
  const [value, setValue] = useState('');
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => { if (state && !ref.current?.open) ref.current?.showModal(); }, [state]);
  const ask = (a: Ask) => new Promise<string | null>((resolve) => { setValue(''); setState({ ...a, resolve }); });
  const close = (answer: string | null) => { state?.resolve(answer); ref.current?.close(); setState(null); };
  const submit = (e: FormEvent) => { e.preventDefault(); close(value || 'ok'); };
  return (
    <AskContext.Provider value={ask}>
      {children}
      {state && (
        <dialog ref={ref} className="modal" aria-labelledby="ask-title" onCancel={(e) => { e.preventDefault(); close(null); }}>
          <form onSubmit={submit}>
            <h2 id="ask-title">{state.title}</h2>
            {state.text && <p>{state.text}</p>}
            {state.passwordLabel && <Field label={state.passwordLabel}><input type="password" required minLength={10} autoComplete="new-password" autoFocus value={value} onChange={(e) => setValue(e.target.value)} /></Field>}
            {state.word && <Field label={`Ketik ${state.word} untuk melanjutkan`}><input required autoComplete="off" autoCapitalize="characters" autoFocus value={value} onChange={(e) => setValue(e.target.value.toUpperCase())} /></Field>}
            <div className="actions end">
              <button type="button" className="btn" onClick={() => close(null)}>Batal</button>
              <button type="submit" className={'btn ' + (state.danger ? 'danger' : 'primary')} disabled={!!state.word && value !== state.word}>{state.ok || 'Lanjutkan'}</button>
            </div>
          </form>
        </dialog>
      )}
    </AskContext.Provider>
  );
}

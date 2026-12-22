import { createContext, useContext, useEffect, useRef, useState, type FormEvent, type ReactNode } from 'react';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { ago, exact } from './api';
import type { Device, Me, Presence } from './types';

export const MeContext = createContext<Me>({ username: '', role: 'viewer' });
export const useMe = () => useContext(MeContext);

export const PRESENCE: Record<Presence, string> = { active: 'Aktif', stale: 'Lama diam', offline: 'Offline' };
export const STATUS: Record<string, string> = { queued: 'Antre', running: 'Berjalan', waiting_transfer: 'Menunggu transfer', completed: 'Selesai', failed: 'Gagal', unknown: 'Tidak pasti', cancelled: 'Dibatalkan', expired: 'Kedaluwarsa' };
const TONE: Record<string, string> = { active: 'up', completed: 'up', stale: 'late', queued: 'late', running: 'late', waiting_transfer: 'late', offline: 'down', failed: 'down', unknown: 'down' };

export const Badge = ({ kind, children }: { kind: string; children: ReactNode }) => <span className={'badge ' + (TONE[kind] || '')}>{children}</span>;
export const PresenceBadge = ({ value }: { value: Presence }) => <Badge kind={value}>{PRESENCE[value] || '-'}</Badge>;
export const Time = ({ value }: { value: string | null }) => <time title={exact(value)}>{ago(value)}</time>;
export const Field = ({ label, children }: { label: string; children: ReactNode }) => <label className="field"><span>{label}</span>{children}</label>;

export function PageHead({ title, sub, children }: { title: ReactNode; sub?: ReactNode; children?: ReactNode }) {
  return <header className="pagehead"><div><h1>{title}</h1>{sub && <p>{sub}</p>}</div>{children}</header>;
}
export const Card = ({ title, aside, children, flush }: { title?: ReactNode; aside?: ReactNode; children: ReactNode; flush?: boolean }) => (
  <section className={'card' + (flush ? ' flush' : '')}>
    {(title || aside) && <div className="cardhead"><h2>{title}</h2>{aside}</div>}
    {children}
  </section>
);
export const Empty = ({ children }: { children: ReactNode }) => <div className="empty">{children}</div>;
export function Loading({ error }: { error: string }) {
  return error ? <div className="empty bad" role="alert">{error}</div> : <div className="empty" role="status">Memuat…</div>;
}

export function DeviceTable({ devices, onOpen, empty }: { devices: Device[]; onOpen: (key: string) => void; empty: string }) {
  if (!devices.length) return <Empty>{empty}</Empty>;
  return (
    <table className="table">
      <thead><tr><th>Serial</th><th>Model</th><th>Alamat IP</th><th>Inform terakhir</th><th>Status</th></tr></thead>
      <tbody>
        {devices.map((d) => (
          <tr key={d.id} className="clickable" onClick={() => onOpen(d.device_key)}>
            <td data-label="Serial"><button type="button" className="link mono">{d.serial_number}</button></td>
            <td data-label="Model">{[d.manufacturer, d.model_name].filter(Boolean).join(' ') || '-'}</td>
            <td data-label="IP" className="mono">{d.last_ip || '-'}</td>
            <td data-label="Inform"><Time value={d.last_inform_at} /></td>
            <td data-label="Status"><PresenceBadge value={d.presence} /></td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function Pager({ page, total, per, go }: { page: number; total: number; per: number; go: (page: number) => void }) {
  const pages = Math.max(1, Math.ceil(total / per));
  return (
    <div className="pager">
      <span>{total ? `${(page - 1) * per + 1}–${Math.min(page * per, total)} dari ${total}` : '0 data'}</span>
      <button type="button" className="btn icon" aria-label="Sebelumnya" disabled={page <= 1} onClick={() => go(page - 1)}><ChevronLeft size={16} /></button>
      <button type="button" className="btn icon" aria-label="Berikutnya" disabled={page >= pages} onClick={() => go(page + 1)}><ChevronRight size={16} /></button>
    </div>
  );
}

/* Dialog pengganti confirm()/prompt(): kata sandi tidak pernah tampil terang. */
type Ask = { title: string; text?: string; ok?: string; danger?: boolean; passwordLabel?: string };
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
        <dialog ref={ref} onCancel={(e) => { e.preventDefault(); close(null); }}>
          <form onSubmit={submit}>
            <h2>{state.title}</h2>
            {state.text && <p>{state.text}</p>}
            {state.passwordLabel && <Field label={state.passwordLabel}><input type="password" required minLength={10} autoComplete="new-password" autoFocus value={value} onChange={(e) => setValue(e.target.value)} /></Field>}
            <div className="end">
              <button type="button" className="btn" onClick={() => close(null)}>Batal</button>
              <button type="submit" className={'btn ' + (state.danger ? 'danger' : 'primary')}>{state.ok || 'Lanjutkan'}</button>
            </div>
          </form>
        </dialog>
      )}
    </AskContext.Provider>
  );
}

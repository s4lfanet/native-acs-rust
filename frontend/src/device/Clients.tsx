import { useState } from 'react';
import { RotateCw } from 'lucide-react';
import { api, useLoad } from '../api';
import { Card, Empty } from '../ui';
import { Copyable } from '../components/Copy';

export type Client = { name: string; ip: string; mac: string; link: '' | 'wifi' | 'lan'; wifi: string; ssid: string; signal: string; snr?: string; rate?: string; mode?: string };
const SHOWN = 8;

export const place = (c: Client) => (c.link === 'lan' ? 'Kabel LAN' : c.link === 'wifi' ? c.ssid || (c.wifi ? 'WiFi ' + c.wifi : 'WiFi') : '-');

/** Perangkat pelanggan yang tersambung, dari pembacaan terakhir modem. */
export default function Clients({ deviceKey, tr181, canOperate, onQueued }: { deviceKey: string; tr181: boolean; canOperate: boolean; onQueued: () => void }) {
  const { data } = useLoad(() => api<{ clients: Client[] }>(`/devices/${encodeURIComponent(deviceKey)}/config`), [deviceKey]);
  const [all, setAll] = useState(false);
  const [note, setNote] = useState<{ text: string; tone: string } | null>(null);
  if (!data) return null;
  const { clients } = data;
  const wifi = clients.filter((c) => c.link === 'wifi').length;
  const read = async () => {
    try {
      // Dua tugas: modem tanpa tabel host tetap memberi daftar WiFi, dan sebaliknya.
      for (const name of tr181 ? ['Device.WiFi.AccessPoint.', 'Device.Hosts.'] : ['InternetGatewayDevice.LANDevice.1.WLANConfiguration.', 'InternetGatewayDevice.LANDevice.1.Hosts.']) {
        await api('/tasks', { method: 'POST', body: { device_key: deviceKey, request: { rpc: 'GetParameterValues', names: [name] }, created_by: 'web', expires_in_secs: 600 } });
      }
      setNote(null); onQueued();
    } catch (e) { setNote({ text: (e as Error).message, tone: 'bad' }); }
  };
  return (
    <Card title={`Perangkat terhubung${clients.length ? ` (${clients.length})` : ''}`} flush aside={canOperate && <button type="button" className="btn small" onClick={read}><RotateCw size={14} aria-hidden="true" />Baca dari modem</button>}>
      {note && <p className={'pad msg ' + note.tone} role="alert">{note.text}</p>}
      {clients.length ? (
        <>
          <table className="table clients">
            <thead><tr><th>Nama</th><th>Tersambung ke</th><th>Alamat IP</th><th>MAC</th><th>Sinyal</th></tr></thead>
            <tbody>{(all ? clients : clients.slice(0, SHOWN)).map((c) => (
              <tr key={c.mac + c.ip}>
                <td data-label="Nama">{c.name || 'Tanpa nama'}</td><td data-label="Tersambung ke">{place(c)}</td>
                <td data-label="Alamat IP" className="mono">{c.ip || '-'}</td><td data-label="MAC" className="mono">{c.mac ? <Copyable value={c.mac} what="MAC" /> : '-'}</td>
                <td data-label="Sinyal">{c.signal ? c.signal + (/^-?\d+$/.test(c.signal) && Number(c.signal) < 0 ? ' dBm' : '') : '-'}
                  {(c.mode || c.rate || c.snr) && <div className="muted">{[c.mode, c.rate && 'laju ' + c.rate, c.snr && 'SNR ' + c.snr].filter(Boolean).join(', ')}</div>}</td>
              </tr>
            ))}</tbody>
          </table>
          <p className="pad muted">{wifi} lewat WiFi, {clients.length - wifi} lainnya, menurut pembacaan terakhir. {clients.length > SHOWN && <button type="button" className="link" onClick={() => setAll(!all)}>{all ? 'Tampilkan sebagian' : `Tampilkan semua ${clients.length}`}</button>}</p>
        </>
      ) : <Empty>Tidak ada perangkat pada pembacaan terakhir, atau modem belum melaporkannya.</Empty>}
    </Card>
  );
}

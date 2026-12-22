import { Card } from '../ui';
import type { StateItem } from '../types';

/** Ambang redaman terima ONU GPON: di bawah −27 dBm di luar batas, −27 s.d. −25 mepet. */
const rxTone = (v: number) => (v < -27 ? 'bad' : v < -25 ? 'warn' : 'ok');
const uptime = (v: string) => {
  const s = Number(v);
  return s >= 86400 ? `${Math.floor(s / 86400)} hari ${Math.floor((s % 86400) / 3600)} jam` : `${Math.floor(s / 3600)} jam ${Math.floor((s % 3600) / 60)} menit`;
};
const ITEMS: [string, string, ((v: string) => string)?][] = [
  ['optical.rx_power', 'Redaman terima (RX)', (v) => v + ' dBm'], ['optical.tx_power', 'Daya pancar (TX)', (v) => v + ' dBm'],
  ['optical.temperature', 'Suhu optik', (v) => v + ' °C'], ['wan.pppoe_username', 'Akun PPPoE'], ['wan.ip', 'IP WAN'], ['wan.status', 'Status WAN'],
  ['wifi.ssid_24', 'WiFi 2,4 GHz'], ['wifi.ssid_5', 'WiFi 5 GHz'], ['wifi.clients_24', 'Klien 2,4 GHz'], ['wifi.clients_5', 'Klien 5 GHz'],
  ['lan.hosts', 'Perangkat di LAN'], ['device.uptime', 'Lama menyala', uptime],
];

export default function Summary({ state }: { state: StateItem[] }) {
  const by = new Map(state.map((s) => [s.domain, s]));
  const shown = ITEMS.filter(([d]) => by.has(d));
  return (
    <Card title="Kondisi layanan">
      {shown.length ? (
        <dl className="facts">{shown.map(([domain, label, format]) => {
          const s = by.get(domain)!;
          const tone = domain === 'optical.rx_power' && s.valid ? rxTone(Number(s.value)) : '';
          return (
            <div key={domain}>
              <dt>{label}</dt>
              <dd className={tone && 'tone-' + tone}>{s.valid && s.value !== null && s.value !== '' ? (format ? format(s.value) : s.value) : '-'}</dd>
              {s.note && <small>{s.note}</small>}
            </div>
          );
        })}</dl>
      ) : <p className="muted">Belum ada data. Tekan “Segarkan parameter”, lalu tunggu modem terhubung.</p>}
    </Card>
  );
}

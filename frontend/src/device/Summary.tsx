import { Card } from '../ui';
import type { StateItem } from '../types';
import { ExternalLink } from 'lucide-react';
import { rxTone, uptime, webUrl } from '../reading';

const ITEMS: [string, string, ((v: string) => string)?][] = [
  ['optical.rx_power', 'Redaman terima (RX)', (v) => v + ' dBm'], ['optical.tx_power', 'Daya pancar (TX)', (v) => v + ' dBm'],
  ['optical.temperature', 'Suhu optik', (v) => v + ' °C'], ['wan.pppoe_username', 'Akun PPPoE'], ['wan.ip', 'IP WAN'], ['wan.status', 'Status WAN'],
  ['wifi.ssid_24', 'WiFi 2,4 GHz'], ['wifi.ssid_5', 'WiFi 5 GHz'], ['wifi.clients_24', 'Klien 2,4 GHz'], ['wifi.clients_5', 'Klien 5 GHz'],
  ['lan.hosts', 'Perangkat di LAN'], ['device.uptime', 'Lama menyala', uptime],
];

export default function Summary({ state, manufacturer }: { state: StateItem[]; manufacturer: string | null }) {
  const by = new Map(state.map((s) => [s.domain, s]));
  const shown = ITEMS.filter(([d]) => by.has(d));
  return (
    <Card title="Kondisi layanan">
      {shown.length ? (
        <dl className="facts">{shown.map(([domain, label, format]) => {
          const s = by.get(domain)!;
          const web = domain === 'wan.ip' && s.valid ? webUrl(s.value, manufacturer) : null;
          const tone = domain === 'optical.rx_power' && s.valid ? rxTone(Number(s.value)) : '';
          return (
            <div key={domain}>
              <dt>{label}</dt>
              <dd className={tone && 'tone-' + tone}>{s.valid && s.value !== null && s.value !== '' ? (format ? format(s.value) : s.value) : '-'}</dd>
              {web && <small><a className="link" href={web} target="_blank" rel="noopener noreferrer">Buka web modem <ExternalLink size={12} aria-hidden="true" /></a></small>}
              {s.note && <small>{s.note}</small>}
            </div>
          );
        })}</dl>
      ) : <p className="muted">Belum ada data. Tekan “Segarkan parameter”, lalu tunggu modem terhubung.</p>}
    </Card>
  );
}

/** Saringan daftar perangkat: nama parameter di alamat halaman sama dengan yang dikirim ke server. */
export const FILTERS = ['q', 'presence', 'rx', 'vendor', 'model', 'version', 'tag', 'state'] as const;
export type FilterKey = (typeof FILTERS)[number];
export type Filters = Partial<Record<FilterKey, string>>;

/** Nilai untuk modem yang tidak punya data itu. */
export const NONE = '-';

export const RX: [string, string][] = [
  ['critical', 'Kritis, di bawah -27 dBm'], ['weak', 'Lemah, -25 sampai -27 dBm'], ['good', 'Baik, -20 sampai -25 dBm'],
  ['strong', 'Kuat, di atas -20 dBm'], ['none', 'Belum terbaca'],
];
export const STATES: [string, string][] = [
  ['queued', 'Punya tugas antre'], ['failed', 'Tugas gagal dalam 24 jam'], ['rebooted', 'Reboot dalam 24 jam'],
  ['new', 'Baru masuk dalam 24 jam'], ['hot', 'Suhu 60 °C atau lebih'], ['no_pppoe', 'PPPoE tidak terbaca'],
];

export function readFilters(params: URLSearchParams): Filters {
  const out: Filters = {};
  for (const key of FILTERS) { const v = params.get(key); if (v) out[key] = v; }
  // Alamat lama memakai `status`.
  const status = params.get('status');
  if (status && !out.presence) out.presence = status;
  return out;
}

const LABEL: Record<FilterKey, string> = { q: 'Cari', presence: 'Status', rx: 'Redaman', vendor: 'Merek', model: 'Model', version: 'Firmware', tag: 'Tag', state: 'Kondisi' };
export function describe(key: FilterKey, value: string) {
  if (value === NONE) return key === 'tag' ? 'Tanpa tag' : `${LABEL[key]}: tidak dilaporkan`;
  const named = new Map(key === 'rx' ? RX : key === 'state' ? STATES : []).get(value);
  return key === 'state' ? named ?? value : `${LABEL[key]}: ${named ?? value}`;
}

/* Ambang redaman terima ONU GPON: di bawah −27 dBm di luar batas, −27 s.d. −25 mepet. */
export const rxTone = (v: number) => (v < -27 ? 'bad' : v < -25 ? 'warn' : 'ok');

export function uptime(v: string | number) {
  const s = Number(v);
  return s >= 86400 ? `${Math.floor(s / 86400)} hari ${Math.floor((s % 86400) / 3600)} jam` : `${Math.floor(s / 3600)} jam ${Math.floor((s % 3600) / 60)} menit`;
}

/** Alamat halaman web modem. Nokia (ALCL) hanya melayani HTTPS. IP berasal dari modem, jadi bentuknya diperiksa. */
export function webUrl(ip: string | null | undefined, manufacturer: string | null | undefined) {
  if (!ip || ip === '0.0.0.0' || !/^(\d{1,3}(\.\d{1,3}){3}|[0-9a-f:]*:[0-9a-f:]+)$/i.test(ip)) return null;
  const secure = /alcl|alcatel|nokia/i.test(manufacturer ?? '');
  return `${secure ? 'https' : 'http'}://${ip.includes(':') ? `[${ip}]` : ip}/`;
}

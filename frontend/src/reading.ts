/* Ambang redaman terima ONU GPON: di bawah −27 dBm di luar batas, −27 s.d. −25 mepet. */
export const rxTone = (v: number) => (v < -27 ? 'bad' : v < -25 ? 'warn' : 'ok');

export function uptime(v: string | number) {
  const s = Number(v);
  return s >= 86400 ? `${Math.floor(s / 86400)} hari ${Math.floor((s % 86400) / 3600)} jam` : `${Math.floor(s / 3600)} jam ${Math.floor((s % 3600) / 60)} menit`;
}

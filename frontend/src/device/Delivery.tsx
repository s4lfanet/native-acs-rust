import { useEffect, useRef, useState } from 'react';
import { api, refreshAll } from '../api';
import type { Task } from '../types';

export type Wake = { status: string; detail: string; at: number } | null;
type Data = { tasks: Task[]; wake?: Wake };
const EVERY_MS = 1500;
/** Setelah ini modem memang belum terhubung; muat ulang berkala halaman sudah cukup. */
const WATCH_MS = 90_000;

/* Tugas latar (dibuat ACS sendiri) tidak ditunggu teknisi. */
const waiting = (tasks: Task[]) => tasks.filter((t) => ['queued', 'running'].includes(t.status) && (!t.created_by?.startsWith('acs-') || t.created_by === 'acs-workflow'));

function message(n: number, running: boolean, wake: Wake | undefined) {
  if (running) return 'Modem terhubung, perintah sedang dijalankan…';
  const what = n > 1 ? n + ' tugas' : '1 tugas';
  if (!wake) return `${what} menunggu modem terhubung.`;
  if (wake.status === 'sent') return `Modem sudah dipanggil, menunggu ia membuka sesi. ${what} menunggu.`;
  return `${what} menunggu Inform berikutnya. Modem belum bisa dipanggil: ${wake.detail}.`;
}

/** Pantau tugas yang baru dikirim, lalu muat ulang halaman begitu selesai. */
export function Delivery({ deviceKey, tasks, wake }: Data & { deviceKey: string }) {
  const [live, setLive] = useState<Data | null>(null);
  const newest = tasks[0]?.id ?? 0;
  const pending = waiting(tasks).length > 0;
  const since = useRef(0);
  useEffect(() => {
    setLive(null);
    if (!pending) return;
    since.current = Date.now();
    const id = setInterval(async () => {
      if (Date.now() - since.current > WATCH_MS) return clearInterval(id);
      try {
        const next = await api<Data>('/tasks?limit=10&device_key=' + encodeURIComponent(deviceKey));
        setLive(next);
        if (!waiting(next.tasks).length) { clearInterval(id); refreshAll(); }
      } catch { /* coba lagi pada putaran berikutnya */ }
    }, EVERY_MS);
    return () => clearInterval(id);
  }, [deviceKey, newest, pending]);

  const now = live ?? { tasks, wake };
  const list = waiting(now.tasks);
  if (!list.length) return null;
  const failed = !!now.wake && now.wake.status !== 'sent';
  return <p className={'banner' + (failed ? '' : ' info')} role="status">{message(list.length, list.some((t) => t.status === 'running'), now.wake)}</p>;
}

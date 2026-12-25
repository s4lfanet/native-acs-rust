import { useEffect, useState, useSyncExternalStore } from 'react';
import { api } from './api';

export type Branding = { company: string; logo: string };

let value: Branding = { company: '', logo: '' };
const listeners = new Set<() => void>();
const subscribe = (fn: () => void) => { listeners.add(fn); return () => { listeners.delete(fn); }; };

export function setBranding(next: Branding) {
  value = next;
  listeners.forEach((fn) => fn());
}

/** Nama dan logo perusahaan; gagal dimuat = tampilan bawaan. */
export function useBranding() {
  useEffect(() => { api<Branding>('/branding').then(setBranding).catch(() => {}); }, []);
  return useSyncExternalStore(subscribe, () => value);
}

/** Buang pinggiran kosong (transparan atau warna polos) supaya logonya sendiri yang tampil besar. */
export function trim(img: ImageBitmap | HTMLImageElement) {
  const canvas = document.createElement('canvas');
  const scale = Math.min(1, 1600 / Math.max(img.width, img.height));
  const w = (canvas.width = Math.max(1, Math.round(img.width * scale)));
  const h = (canvas.height = Math.max(1, Math.round(img.height * scale)));
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  ctx.drawImage(img, 0, 0, w, h);
  const px = ctx.getImageData(0, 0, w, h).data;
  // Hampir transparan selalu kosong; kalau kiri atas berwarna, warna itu latarnya.
  const blank = (i: number) => px[i + 3] < 24 || (px[3] >= 24 && [0, 1, 2].every((c) => Math.abs(px[i + c] - px[c]) <= 20));
  let left = w, top = h, right = -1, bottom = -1;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    if (blank((y * w + x) * 4)) continue;
    left = Math.min(left, x); right = Math.max(right, x); top = Math.min(top, y); bottom = y;
  }
  return right < 0 ? { canvas, x: 0, y: 0, w, h } : { canvas, x: left, y: top, w: right - left + 1, h: bottom - top + 1 };
}

/** Logo tersimpan yang masih berpinggiran kosong dipangkas saat ditampilkan, tanpa unggah ulang. */
export function useTrimmed(src: string) {
  const [out, setOut] = useState({ src: '', url: '' });
  useEffect(() => {
    if (!src) return;
    const img = new Image();
    img.onload = () => {
      const cut = trim(img);
      const canvas = document.createElement('canvas');
      canvas.width = cut.w; canvas.height = cut.h;
      canvas.getContext('2d')!.drawImage(cut.canvas, cut.x, cut.y, cut.w, cut.h, 0, 0, cut.w, cut.h);
      setOut({ src, url: canvas.toDataURL('image/png') });
    };
    img.src = src;
  }, [src]);
  return out.src === src ? out.url : src;
}

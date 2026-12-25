import { useEffect, useSyncExternalStore } from 'react';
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

import { useEffect, useState, type ReactNode } from 'react';
import { Copy as CopyIcon } from 'lucide-react';

const TOAST = 'acs:toast';
export const toast = (text: string) => dispatchEvent(new CustomEvent(TOAST, { detail: text }));

/** navigator.clipboard tidak ada di http biasa, jadi ada jalur cadangan. */
export async function copyText(value: string, what: string) {
  try {
    if (navigator.clipboard && isSecureContext) await navigator.clipboard.writeText(value);
    else {
      const area = document.createElement('textarea');
      area.value = value;
      area.setAttribute('readonly', '');
      area.className = 'sr-only';
      (document.querySelector('dialog[open]') ?? document.body).append(area);
      area.select();
      const ok = document.execCommand('copy');
      area.remove();
      if (!ok) throw new Error();
    }
    toast(what + ' disalin');
  } catch {
    toast('Tidak bisa menyalin. Pilih teksnya secara manual.');
  }
}

export function Copyable({ value, what, children }: { value: string; what: string; children?: ReactNode }) {
  return (
    <span className="copy">
      <span>{children ?? value}</span>
      <button type="button" className="ghost" aria-label={'Salin ' + what} title={'Salin ' + what} onClick={() => copyText(value, what)}><CopyIcon size={14} aria-hidden="true" /></button>
    </span>
  );
}

export function Toast() {
  const [text, setText] = useState('');
  useEffect(() => {
    let timer = 0;
    const show = (e: Event) => { setText((e as CustomEvent<string>).detail); clearTimeout(timer); timer = window.setTimeout(() => setText(''), 2500); };
    addEventListener(TOAST, show);
    return () => { removeEventListener(TOAST, show); clearTimeout(timer); };
  }, []);
  return <div className="toast" role="status">{text}</div>;
}

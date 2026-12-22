import { useEffect, useRef, useState } from 'react';

type Tip = { text: string; el: Element } | null;

/** Satu tooltip untuk semua elemen ber-`data-tip`, muncul saat disorot maupun difokus lewat papan ketik. */
export function Tooltip() {
  const [tip, setTip] = useState<Tip>(null);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const show = (e: Event) => {
      const el = (e.target as Element).closest?.('[data-tip]');
      if (e.type === 'focusin' && !(e.target as Element).matches(':focus-visible')) return;
      setTip(el ? { text: el.getAttribute('data-tip')!, el } : null);
    };
    const hide = () => setTip(null);
    const escape = (e: KeyboardEvent) => { if (e.key === 'Escape') hide(); };
    const pointer = (e: PointerEvent) => { if (e.pointerType === 'mouse') show(e); };
    addEventListener('pointerover', pointer);
    addEventListener('focusin', show);
    addEventListener('focusout', hide);
    addEventListener('pointerdown', hide);
    addEventListener('keydown', escape);
    addEventListener('scroll', hide, true);
    return () => {
      removeEventListener('pointerover', pointer); removeEventListener('focusin', show); removeEventListener('focusout', hide);
      removeEventListener('pointerdown', hide); removeEventListener('keydown', escape); removeEventListener('scroll', hide, true);
    };
  }, []);
  useEffect(() => {
    if (!tip || !box.current) return;
    const a = tip.el.getBoundingClientRect(), b = box.current;
    const side = tip.el.closest('.sidebar');
    const left = side ? a.right + 10 : Math.min(innerWidth - b.offsetWidth - 8, Math.max(8, a.left + a.width / 2 - b.offsetWidth / 2));
    const top = side ? a.top + a.height / 2 - b.offsetHeight / 2 : a.bottom + 6;
    Object.assign(b.style, { left: left + 'px', top: top + 'px' });
  }, [tip]);
  return tip && <div ref={box} className="tip" aria-hidden="true">{tip.text}</div>;
}

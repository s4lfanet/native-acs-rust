import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

/** Menu tarik-turun: dirender di luar panel agar tidak terpotong, Escape dan klik luar menutup, panah berpindah. */
export function Menu({ label, buttonClass = 'btn', children, tip, ariaLabel }: { label: ReactNode; buttonClass?: string; children: ReactNode; tip?: string; ariaLabel?: string }) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const items = () => [...(list.current?.querySelectorAll<HTMLElement>('a,button') ?? [])];
  const close = (focus = true) => { setOpen(false); if (focus) button.current?.focus(); };

  useLayoutEffect(() => {
    if (!open || !button.current || !list.current) return;
    const b = button.current.getBoundingClientRect();
    const { offsetWidth: w, offsetHeight: h } = list.current;
    const left = b.left + w > innerWidth - 12 ? b.right - w : b.left;
    const top = b.bottom + 6 + h > innerHeight - 8 && b.top - h - 6 > 8 ? b.top - h - 6 : b.bottom + 6;
    Object.assign(list.current.style, { left: Math.max(12, left) + 'px', top: top + 'px' });
    items()[0]?.focus({ preventScroll: true });
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const outside = (e: Event) => {
      const t = e.target as Node;
      if (!list.current?.contains(t) && !button.current?.contains(t)) setOpen(false);
    };
    const moved = () => setOpen(false);
    addEventListener('pointerdown', outside);
    addEventListener('resize', moved);
    addEventListener('scroll', moved, true);
    return () => { removeEventListener('pointerdown', outside); removeEventListener('resize', moved); removeEventListener('scroll', moved, true); };
  }, [open]);

  const keys = (e: KeyboardEvent) => {
    if (e.key === 'Escape') { e.preventDefault(); return close(); }
    if (e.key === 'Tab') return setOpen(false);
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    all[(at + (e.key === 'ArrowDown' ? 1 : all.length - 1)) % all.length]?.focus();
  };

  return (
    <div className="menu">
      <button ref={button} type="button" className={buttonClass} aria-expanded={open} aria-haspopup="true" data-tip={tip} aria-label={ariaLabel} onClick={() => setOpen(!open)}>{label}</button>
      {open && createPortal(<div ref={list} className="menu-list" onKeyDown={keys} onClick={(e) => { if ((e.target as HTMLElement).closest('a,button')) close(false); }}>{children}</div>, button.current?.closest('dialog') ?? document.body)}
    </div>
  );
}

import { type KeyboardEvent } from 'react';

/** Tab di layar lebar; di area sempit menjadi pilihan tarik-turun agar tidak perlu digeser ke samping. */
export function Tabs({ tabs, current, onChange, label, idBase }: { tabs: [string, string][]; current: string; onChange: (key: string) => void; label: string; idBase: string }) {
  const keys = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? tabs.length - 1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = tabs[(tabs.findIndex(([k]) => k === current) + step) % tabs.length][0];
    onChange(next);
    e.currentTarget.querySelector<HTMLElement>('#' + idBase + '-' + next)?.focus();
  };
  return (
    <>
      <div className="tabs" role="tablist" aria-label={label} onKeyDown={keys}>
        {tabs.map(([k, text]) => <button type="button" role="tab" id={idBase + '-' + k} aria-selected={k === current} tabIndex={k === current ? 0 : -1} key={k} onClick={() => onChange(k)}>{text}</button>)}
      </div>
      <select className="tabselect" aria-label={label} value={current} onChange={(e) => { onChange(e.target.value); e.target.blur(); }}>{tabs.map(([k, text]) => <option key={k} value={k}>{text}</option>)}</select>
    </>
  );
}

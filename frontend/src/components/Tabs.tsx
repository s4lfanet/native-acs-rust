import { type KeyboardEvent } from 'react';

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
    <div className="tabs" role="tablist" aria-label={label} onKeyDown={keys}>
      {tabs.map(([k, text]) => <button type="button" role="tab" id={idBase + '-' + k} aria-selected={k === current} tabIndex={k === current ? 0 : -1} key={k} onClick={() => onChange(k)}>{text}</button>)}
    </div>
  );
}

import { Link } from 'react-router-dom';

export type Slice = { label: string; note?: string; n: number; tone?: 'up' | 'late' | 'down' | 'none'; to?: string };

/** Daftar jumlah dengan batang sebanding total. Angkanya selalu tertulis; batang hanya pembanding. */
export function Distribution({ items, total }: { items: Slice[]; total: number }) {
  return (
    <ul className="dist">
      {items.map((s) => (
        <li key={s.label}>
          <span className="name">{s.to ? <Link to={s.to}>{s.label}</Link> : s.label}{s.note && <small>{s.note}</small>}</span>
          <b>{s.n}</b>
          <small>{total ? Math.round((s.n / total) * 100) : 0}%</small>
          <svg aria-hidden="true"><rect className="track" width="100%" height="100%" /><rect className={s.tone ?? 'plain'} width={`${total ? (s.n / total) * 100 : 0}%`} height="100%" /></svg>
        </li>
      ))}
    </ul>
  );
}

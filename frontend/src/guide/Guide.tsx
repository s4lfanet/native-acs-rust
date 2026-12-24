import { useEffect, useRef, type ReactNode } from 'react';
import { Link } from 'react-router-dom';
import { ArrowRight, ChevronDown, X } from 'lucide-react';
import { useMe } from '../ui';
import { copyText } from '../components/Copy';
import type { Block, Section, Topic } from './content';

/** **tebal** dan `kode`. */
const inline = (text: string): ReactNode[] => text.split(/(\*\*[^*]+\*\*|`[^`]+`)/).map((part, i) =>
  part.startsWith('**') ? <strong key={i}>{part.slice(2, -2)}</strong> : part.startsWith('`') ? <code key={i}>{part.slice(1, -1)}</code> : part);

function Body({ block }: { block: Block }) {
  if (typeof block === 'string') return <p>{inline(block)}</p>;
  if ('steps' in block) return <ol className="howto">{block.steps.map((s) => <li key={s}>{inline(s)}</li>)}</ol>;
  if ('list' in block) return <ul className="points">{block.list.map((s) => <li key={s}>{inline(s)}</li>)}</ul>;
  if ('rows' in block) return <dl className="meaning">{block.rows.map(([k, v]) => <div key={k}><dt>{inline(k)}</dt><dd>{inline(v)}</dd></div>)}</dl>;
  if ('warn' in block) return <p className="msg warn"><strong>Perhatian.</strong> {inline(block.warn)}</p>;
  return <div className="command"><pre>{block.code}</pre><button type="button" className="btn small" onClick={() => copyText(block.code, 'Perintah')}>Salin</button></div>;
}

export function Sections({ sections, open }: { sections: Section[]; open: 'first' | 'all' }) {
  return (
    <div className="guide-list">{sections.map((s, i) => (
      <details key={s.title} open={open === 'all' || i === 0}>
        <summary><span>{s.title}</span><ChevronDown size={18} aria-hidden="true" /></summary>
        <div className="guide-body">{s.body.map((b, j) => <Body key={j} block={b} />)}</div>
      </details>
    ))}</div>
  );
}

/** Panduan halaman yang sedang dibuka, di panel samping agar pekerjaan di halaman tidak hilang. */
export function GuideDrawer({ topic, close }: { topic: Topic; close: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const admin = useMe().role === 'admin';
  useEffect(() => { if (!ref.current?.open) ref.current?.showModal(); }, []);
  return (
    <dialog ref={ref} className="guide-drawer" aria-labelledby="guide-title" onClose={close} onClick={(e) => { if (e.target === e.currentTarget) ref.current?.close(); }}>
      <header>
        <div><h2 id="guide-title">Panduan: {topic.title}</h2><p>{topic.summary}</p></div>
        <button type="button" className="btn icon" aria-label="Tutup panduan" onClick={() => ref.current?.close()}><X size={18} aria-hidden="true" /></button>
      </header>
      <div className="guide-scroll">
        {topic.admin && !admin && <p className="msg warn">Halaman ini hanya bisa dipakai admin.</p>}
        <Sections key={topic.id} sections={topic.sections} open="first" />
        <Link className="btn" to={'/panduan/' + topic.id} onClick={() => ref.current?.close()}>Buka Pusat panduan<ArrowRight size={16} aria-hidden="true" /></Link>
      </div>
    </dialog>
  );
}

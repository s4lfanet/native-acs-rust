import { useState } from 'react';
import { Link, Navigate, useNavigate, useParams } from 'react-router-dom';
import { Search } from 'lucide-react';
import { Card, Empty, PageHead, useMe } from '../ui';
import { Sections } from '../guide/Guide';
import { TOPICS, searchGuide } from '../guide/content';

export default function GuideCenter() {
  const { topic: id } = useParams();
  const navigate = useNavigate();
  const me = useMe();
  const [query, setQuery] = useState('');
  const topic = TOPICS.find((t) => t.id === (id ?? TOPICS[0].id));
  if (!topic) return <Navigate to="/panduan" replace />;
  const needle = query.trim();
  const found = needle ? searchGuide(needle) : [];
  const usable = topic.route && (!topic.admin || me.role === 'admin') && !(topic.id === 'akun' && me.machine_token);
  const go = (to: string) => { setQuery(''); navigate('/panduan/' + to); };
  return (
    <>
      <PageHead title="Pusat panduan" sub="Cara memakai setiap halaman Native ACS" />
      <div className="toolbar">
        <div className="search" role="search"><Search size={16} aria-hidden="true" /><input type="search" aria-label="Cari panduan" placeholder="Cari, mis. ganti WiFi, URL ACS, 9005" value={query} onChange={(e) => setQuery(e.target.value)} /></div>
        <select className="only-guide-phone" aria-label="Pilih topik" value={topic.id} onChange={(e) => go(e.target.value)}>{TOPICS.map((t) => <option key={t.id} value={t.id}>{t.title}</option>)}</select>
      </div>
      <div className="settings guide">
        <nav aria-label="Topik panduan">{TOPICS.map((t) => <button type="button" key={t.id} aria-current={!needle && t.id === topic.id ? 'page' : undefined} onClick={() => go(t.id)}>{t.title}</button>)}</nav>
        <div className="stack">
          {needle ? (found.length ? found.map((r) => (
            <Card key={r.topic.id + needle} title={r.topic.title} aside={<button type="button" className="link" onClick={() => go(r.topic.id)}>Buka topik</button>}><Sections sections={r.sections} open={found.length < 3 ? 'all' : 'first'} /></Card>
          )) : <Card><Empty>Tidak ada panduan untuk “{needle}”. Coba kata yang lebih umum, misalnya WiFi atau firmware.</Empty></Card>) : (
            <Card key={topic.id} title={topic.title} aside={usable && <Link to={topic.route!}>Buka halaman</Link>}>
              <p className="muted">{topic.summary}{topic.admin && ' Khusus admin.'}</p>
              <Sections sections={topic.sections} open="first" />
            </Card>
          )}
        </div>
      </div>
    </>
  );
}

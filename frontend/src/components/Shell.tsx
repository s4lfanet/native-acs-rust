import { Fragment, useEffect, useRef, useState, type ReactNode } from 'react';
import { Link, useLocation } from 'react-router-dom';
import { ChevronRight, CircleHelp, LogOut, Menu as MenuIcon, PanelLeftClose, PanelLeftOpen, RefreshCw, Timer, TimerOff, UserCog, X } from 'lucide-react';
import { AUTO_KEY, api, refreshAll, storage, useActivity } from '../api';
import type { Me, Status } from '../types';
import { devicesPath } from '../pages/Devices';
import { PageIcon, clockTime } from '../ui';
import { Menu } from './Menu';
import { SidebarBody, isAt, navFor } from './Sidebar';
import { Tooltip } from './Tooltip';
import { Toast } from './Copy';
import { GuideDrawer } from '../guide/Guide';
import { topicFor } from '../guide/content';

const SIDE_KEY = 'acs_sidebar';
const wide = matchMedia('(min-width:1200px)');
const tablet = matchMedia('(max-width:1023px)');

/** Terbuka atau tertutup: pilihan pengguna, kalau belum ada mengikuti lebar layar. Tablet selalu rel ikon. */
function useSidebar() {
  const [choice, setChoice] = useState(() => storage.get('localStorage', SIDE_KEY));
  const [, redraw] = useState(0);
  useEffect(() => {
    const changed = () => redraw((n) => n + 1);
    wide.addEventListener('change', changed);
    tablet.addEventListener('change', changed);
    return () => { wide.removeEventListener('change', changed); tablet.removeEventListener('change', changed); };
  }, []);
  const open = !tablet.matches && (choice ? choice === 'open' : wide.matches);
  const toggle = () => { const next = open ? 'closed' : 'open'; storage.set('localStorage', SIDE_KEY, next); setChoice(next); };
  return { open, toggle };
}

export default function Shell({ me, leave, children }: { me: Me; leave: (m?: string) => void; children: ReactNode }) {
  const [auto, setAuto] = useState(storage.get('localStorage', AUTO_KEY) !== 'off');
  const [version, setVersion] = useState('');
  const [help, setHelp] = useState(false);
  const side = useSidebar();
  const { at, busy } = useActivity();
  const drawer = useRef<HTMLDialogElement>(null);
  const main = useRef<HTMLElement>(null);
  const { pathname } = useLocation();
  const name = me.machine_token ? 'Token admin' : me.username;

  const group = navFor(me).find((g) => g.items.some((i) => isAt(i.to, pathname)));
  const entry = group?.items.find((i) => isAt(i.to, pathname));
  const title = entry?.label ?? (pathname === '/akun' ? 'Akun saya' : 'Halaman');
  const detail = pathname.startsWith('/perangkat/');
  const crumbs: ReactNode[] = [group && group.items.length > 1 && <span>{group.name}</span>, detail ? <Link to={devicesPath()}>{title}</Link> : <span>{title}</span>, detail && <span>Detail perangkat</span>].filter(Boolean);

  // Warna halaman mengikuti bagian menu; di <html> agar dialog ikut.
  const area = group?.area ?? 'administrasi';
  useEffect(() => {
    document.documentElement.dataset.area = area;
    return () => { delete document.documentElement.dataset.area; };
  }, [area]);
  useEffect(() => {
    drawer.current?.close();
    setHelp(false);
    scrollTo(0, 0);
    document.title = (detail ? 'Detail perangkat' : title) + ' · Native ACS';
  }, [pathname]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { api<Status>('/status').then((s) => setVersion(s.version), () => {}); }, []);
  // Laci hanya untuk layar sempit; tutup bila layar diputar atau dilebarkan.
  useEffect(() => {
    const close = () => { if (!tablet.matches) drawer.current?.close(); };
    tablet.addEventListener('change', close);
    return () => tablet.removeEventListener('change', close);
  }, []);

  const toggleAuto = () => { setAuto(!auto); storage.set('localStorage', AUTO_KEY, auto ? 'off' : 'on'); };
  const logout = async () => { try { await api('/auth/logout', { method: 'POST' }); } catch { /* token mesin tidak punya sesi */ } leave(); };
  const openDrawer = () => drawer.current?.showModal();
  const sideLabel = side.open ? 'Ciutkan menu' : 'Lebarkan menu';
  const autoLabel = auto ? 'Muat ulang otomatis: aktif, tiap 15 detik' : 'Muat ulang otomatis: mati';

  return (
    <div className="app" data-sidebar={side.open ? 'open' : 'closed'}>
      <button type="button" className="skip" onClick={() => main.current?.focus()}>Lewati ke isi</button>
      <aside className="sidebar">
        <SidebarBody me={me} compact={!side.open} logout={logout} toggle={
          <button type="button" className="side-toggle" aria-label={sideLabel} aria-expanded={side.open} data-tip={sideLabel} onClick={tablet.matches ? openDrawer : side.toggle}>
            {side.open ? <PanelLeftClose size={18} aria-hidden="true" /> : <PanelLeftOpen size={18} aria-hidden="true" />}
          </button>
        } />
      </aside>
      <dialog ref={drawer} className="drawer" aria-label="Menu utama" onClick={(e) => { if (e.target === e.currentTarget) drawer.current?.close(); }}>
        <SidebarBody me={me} compact={false} logout={logout} onPick={() => drawer.current?.close()} toggle={<button type="button" className="side-toggle" aria-label="Tutup menu" onClick={() => drawer.current?.close()}><X size={20} aria-hidden="true" /></button>} />
      </dialog>
      <div className="work">
        <header className="topbar">
          <button type="button" className="toptool only-phone" aria-label="Buka menu" onClick={openDrawer}><MenuIcon size={20} aria-hidden="true" /></button>
          <nav aria-label="Lokasi halaman" className="crumbnav"><ol className="breadcrumb">
            {crumbs.map((c, i) => <li key={i} aria-current={i === crumbs.length - 1 ? 'page' : undefined}><Fragment>{i > 0 && <ChevronRight className="not-phone" size={14} aria-hidden="true" />}{c}</Fragment></li>)}
          </ol></nav>
          <div className="toptools">
            {at && <span className="updated not-phone">Diperbarui {clockTime(at)}</span>}
            <button type="button" className="toptool not-phone" aria-pressed={auto} data-tip={autoLabel} aria-label="Muat ulang otomatis" onClick={toggleAuto}>{auto ? <Timer size={18} aria-hidden="true" /> : <TimerOff size={18} aria-hidden="true" />}</button>
            {!pathname.startsWith('/panduan') && <button type="button" className="toptool" aria-label="Panduan halaman ini" data-tip="Panduan halaman ini" onClick={() => setHelp(true)}><CircleHelp size={18} aria-hidden="true" /></button>}
            <button type="button" className="toptool" aria-label="Muat ulang" data-tip="Muat ulang" disabled={busy} onClick={refreshAll}><RefreshCw size={18} aria-hidden="true" /></button>
            <Menu buttonClass="toptool" ariaLabel={'Menu pengguna ' + name} label={<span className="userchip" aria-hidden="true">{name.slice(0, 1).toUpperCase()}</span>}>
              <p><strong>{name}</strong><br /><small className="muted">{me.role}{version && ', versi ' + version}</small></p>
              <button type="button" role="menuitemcheckbox" aria-checked={auto} onClick={toggleAuto}>{auto ? <Timer size={16} aria-hidden="true" /> : <TimerOff size={16} aria-hidden="true" />}Muat ulang otomatis: {auto ? 'aktif' : 'mati'}</button>
              {!me.machine_token && <Link to="/akun"><UserCog size={16} aria-hidden="true" />Akun saya</Link>}
              <button type="button" onClick={logout}><LogOut size={16} aria-hidden="true" />Keluar</button>
            </Menu>
          </div>
        </header>
        <main ref={main} tabIndex={-1}><PageIcon.Provider value={entry?.icon ?? UserCog}><div className="page">{children}</div></PageIcon.Provider></main>
      </div>
      {help && <GuideDrawer topic={topicFor(pathname)} close={() => setHelp(false)} />}
      <Tooltip />
      <Toast />
    </div>
  );
}

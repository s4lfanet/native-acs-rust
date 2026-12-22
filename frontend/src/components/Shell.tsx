import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Link, NavLink, useLocation } from 'react-router-dom';
import { ChevronDown, LogOut, Menu as MenuIcon, RefreshCw, RefreshCwOff, UserCog, X } from 'lucide-react';
import { AUTO_KEY, api, storage } from '../api';
import type { Me, Status } from '../types';
import { Menu } from './Menu';
import { ThemeMenu } from './ThemeMenu';
import { Toast } from './Copy';

type Link_ = [string, string];
const matches = (to: string, path: string) => (to === '/' ? path === '/' : path === to || path.startsWith(to + '/'));

/** Lambang: satu serat dari OLT bercabang ke tiga ONT. */
export const Logo = () => (
  <svg width="22" height="22" viewBox="0 0 22 22" aria-hidden="true">
    <path d="M3 11H10M10 11C13 11 13 4 18 4M10 11H18M10 11C13 11 13 18 18 18" fill="none" stroke="#66e7c9" strokeWidth="1.8" />
    <g fill="#66e7c9"><circle cx="3" cy="11" r="2.6" /><circle cx="18.5" cy="4" r="2" /><circle cx="18.5" cy="11" r="2" /><circle cx="18.5" cy="18" r="2" /></g>
  </svg>
);

export default function Shell({ me, leave, children }: { me: Me; leave: (m?: string) => void; children: ReactNode }) {
  const [auto, setAuto] = useState(storage.get('localStorage', AUTO_KEY) !== 'off');
  const [version, setVersion] = useState('');
  const drawer = useRef<HTMLDialogElement>(null);
  const main = useRef<HTMLElement>(null);
  const { pathname } = useLocation();
  const admin = me.role === 'admin';
  const name = me.machine_token ? 'Token admin' : me.username;

  const primary: Link_[] = [['/', 'Ringkasan'], ['/perangkat', 'Perangkat']];
  const groups: [string, Link_[]][] = [
    ['Operasional', [['/tugas', 'Tugas'], ['/gangguan', 'Gangguan'], ...(admin ? [['/massal', 'Operasi massal'] as Link_] : [])]],
    ['Provisioning', [['/provision', 'Provision'], ['/preset', 'Preset'], ...(admin ? [['/firmware', 'Firmware'] as Link_] : [])]],
    ['Sistem', [...(admin ? [['/pengguna', 'Pengguna'] as Link_] : []), ['/sistem', 'Informasi sistem'], ['/pengaturan', 'Pengaturan'], ...(admin ? [['/pembaruan', 'Pembaruan'] as Link_] : []), ...(me.machine_token ? [] : [['/akun', 'Akun saya'] as Link_])]],
  ];

  useEffect(() => {
    drawer.current?.close();
    scrollTo(0, 0);
    const title = [...primary, ...groups.flatMap((g) => g[1])].find(([to]) => matches(to, pathname))?.[1];
    document.title = title ? title + ' · Native ACS' : 'Native ACS';
  }, [pathname]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { api<Status>('/status').then((s) => setVersion(s.version), () => {}); }, []);

  const toggleAuto = () => { setAuto(!auto); storage.set('localStorage', AUTO_KEY, auto ? 'off' : 'on'); };
  const logout = async () => { try { await api('/auth/logout', { method: 'POST' }); } catch { /* token mesin tidak punya sesi */ } leave(); };
  const link = ([to, label]: Link_) => <NavLink key={to} to={to} end={to === '/'} className="navlink" onClick={() => drawer.current?.close()}>{label}</NavLink>;

  return (
    <>
      <button type="button" className="skip" onClick={() => main.current?.focus()}>Lewati ke isi</button>
      <header className="topnav">
        <div className="topnav-in">
          <button type="button" className="navlink nav-compact" aria-label="Buka menu" onClick={() => drawer.current?.showModal()}><MenuIcon size={20} aria-hidden="true" /></button>
          <Link to="/" className="brand" aria-label="Native ACS, ke Ringkasan"><Logo /><span>Native ACS</span></Link>
          <nav className="mainnav" aria-label="Menu utama">
            {primary.map(link)}
            {groups.map(([group, links]) => (
              <Menu key={group} buttonClass={'navlink' + (links.some(([to]) => matches(to, pathname)) ? ' active' : '')} label={<>{group}<ChevronDown size={14} aria-hidden="true" /></>}>
                {links.map(([to, label]) => <NavLink key={to} to={to}>{label}</NavLink>)}
              </Menu>
            ))}
          </nav>
          <div className="navtools">
            <span className="version">{version && 'v' + version}</span>
            <button type="button" className="navlink" aria-pressed={auto} title={auto ? 'Muat ulang otomatis aktif' : 'Muat ulang otomatis mati'} aria-label="Muat ulang otomatis" onClick={toggleAuto}>{auto ? <RefreshCw size={16} aria-hidden="true" /> : <RefreshCwOff size={16} aria-hidden="true" />}</button>
            <ThemeMenu buttonClass="navlink" />
            <Menu buttonClass="navlink" ariaLabel={'Menu pengguna ' + name} label={<><span className="userchip" aria-hidden="true">{name.slice(0, 1).toUpperCase()}</span><span className="username">{name}</span></>}>
              <p><strong>{name}</strong><br /><small className="muted">{me.role}{version && ', versi ' + version}</small></p>
              {!me.machine_token && <Link to="/akun"><UserCog size={16} aria-hidden="true" />Akun saya</Link>}
              <button type="button" onClick={logout}><LogOut size={16} aria-hidden="true" />Keluar</button>
            </Menu>
          </div>
        </div>
      </header>
      <dialog ref={drawer} className="drawer" aria-label="Menu utama" onClick={(e) => { if (e.target === e.currentTarget) drawer.current?.close(); }}>
        <div className="drawer-in">
          <div className="drawer-head">
            <span className="brand"><Logo />Native ACS</span>
            <button type="button" className="navlink nav-compact" aria-label="Tutup menu" onClick={() => drawer.current?.close()}><X size={20} aria-hidden="true" /></button>
          </div>
          <nav aria-label="Menu utama">{primary.map(link)}</nav>
          {groups.map(([group, links]) => <nav key={group} aria-label={group}><h2>{group}</h2>{links.map(link)}</nav>)}
        </div>
      </dialog>
      <main ref={main} tabIndex={-1}>{children}</main>
      <Toast />
    </>
  );
}

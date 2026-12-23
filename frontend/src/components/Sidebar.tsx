import { NavLink } from 'react-router-dom';
import {
  ArrowUpCircle, Boxes, FileCog, HardDriveDownload, LayoutDashboard, ListTodo, LogOut, Router, Server, Settings, TriangleAlert, UserCog, Users, Zap, type LucideIcon,
} from 'lucide-react';
import type { ReactNode } from 'react';
import type { Me } from '../types';
import { ThemeMenu } from './ThemeMenu';

export type NavEntry = { to: string; label: string; icon: LucideIcon };
export type NavGroup = { name: string; items: NavEntry[] };

/** Menu yang boleh dilihat peran ini. Urutannya mengikuti alur kerja teknisi. */
export function navFor(me: Me): NavGroup[] {
  const admin = me.role === 'admin';
  const only = (show: boolean, item: NavEntry) => (show ? [item] : []);
  return [
    { name: 'Ringkasan', items: [{ to: '/', label: 'Dashboard', icon: LayoutDashboard }] },
    { name: 'Manajemen', items: [
      { to: '/perangkat', label: 'Perangkat', icon: Router }, { to: '/tugas', label: 'Tugas', icon: ListTodo }, { to: '/gangguan', label: 'Gangguan', icon: TriangleAlert },
    ] },
    { name: 'Otomasi', items: [
      { to: '/provision', label: 'Provisioning', icon: FileCog }, { to: '/preset', label: 'Preset', icon: Zap }, ...only(admin, { to: '/massal', label: 'Operasi massal', icon: Boxes }),
    ] },
    { name: 'Pemeliharaan', items: [
      ...only(admin, { to: '/firmware', label: 'Firmware', icon: HardDriveDownload }), { to: '/sistem', label: 'Informasi sistem', icon: Server }, ...only(admin, { to: '/pembaruan', label: 'Pembaruan', icon: ArrowUpCircle }),
    ] },
    { name: 'Administrasi', items: [...only(admin, { to: '/pengguna', label: 'Pengguna', icon: Users }), { to: '/pengaturan', label: 'Pengaturan', icon: Settings }] },
  ];
}
export const isAt = (to: string, path: string) => (to === '/' ? path === '/' : path === to || path.startsWith(to + '/'));

/** Lambang: satu serat dari OLT bercabang ke tiga ONT. */
export const Logo = () => (
  <svg width="24" height="24" viewBox="0 0 22 22" aria-hidden="true">
    <path d="M3 11H10M10 11C13 11 13 4 18 4M10 11H18M10 11C13 11 13 18 18 18" fill="none" stroke="var(--logo)" strokeWidth="1.8" />
    <g fill="var(--logo)"><circle cx="3" cy="11" r="2.6" /><circle cx="18.5" cy="4" r="2" /><circle cx="18.5" cy="11" r="2" /><circle cx="18.5" cy="18" r="2" /></g>
  </svg>
);

/** Isi sidebar, dipakai bersama oleh sidebar desktop dan laci di HP. `compact` = hanya ikon. */
export function SidebarBody({ me, compact, logout, toggle, onPick }: { me: Me; compact: boolean; logout: () => void; toggle: ReactNode; onPick?: () => void }) {
  const tip = (label: string) => (compact ? label : undefined);
  const item = ({ to, label, icon: Icon }: NavEntry) => (
    <li key={to}><NavLink to={to} end={to === '/'} className="navitem" data-tip={tip(label)} onClick={onPick}><Icon size={19} strokeWidth={1.75} aria-hidden="true" /><span>{label}</span></NavLink></li>
  );
  return (
    <>
      <div className="side-head">
        <NavLink to="/" className="brand" onClick={onPick} data-tip={tip('Native ACS')}><Logo /><span>Native ACS</span></NavLink>
        {toggle}
      </div>
      <nav className="side-nav" aria-label="Menu utama">
        {navFor(me).map((g) => <section key={g.name} aria-label={g.name} data-area={g.name.toLowerCase()}><h2>{g.name}</h2><ul>{g.items.map(item)}</ul></section>)}
      </nav>
      <div className="side-foot">
        <ul>
          {!me.machine_token && item({ to: '/akun', label: 'Akun saya', icon: UserCog })}
          <li><ThemeMenu buttonClass="navitem" size={19} text tip={compact} /></li>
          <li><button type="button" className="navitem" data-tip={tip('Keluar')} onClick={logout}><LogOut size={19} strokeWidth={1.75} aria-hidden="true" /><span>Keluar</span></button></li>
        </ul>
      </div>
    </>
  );
}

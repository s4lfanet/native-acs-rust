import { NavLink, useLocation } from 'react-router-dom';
import { ArrowUpCircle, BookOpen, Boxes, ChevronDown, Cloud, SlidersHorizontal, Wrench, FileCog, HardDriveDownload, Heart, Send, LayoutDashboard, ListTodo, LogOut, Router, Server, Settings, TriangleAlert, UserCog, Users, Zap, type LucideIcon, Bot, Sparkles } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { storage } from '../api';
import type { Me } from '../types';
import { useBranding, useTrimmed } from '../branding';
import { ThemeMenu } from './ThemeMenu';

export type NavEntry = { to: string; label: string; icon: LucideIcon };
/** `area` menentukan warna halaman (themes.css). `icon` ada = submenu yang bisa dibuka-tutup. */
export type NavGroup = { area: string; name: string; icon?: LucideIcon; items: NavEntry[] };

/** Menu yang boleh dilihat peran ini. Urutannya mengikuti alur kerja teknisi. */
export function navFor(me: Me): NavGroup[] {
  const admin = me.role === 'admin';
  const only = (show: boolean, item: NavEntry) => (show ? [item] : []);
  return [
    { area: 'ringkasan', name: 'Ringkasan', items: [{ to: '/', label: 'Dashboard', icon: LayoutDashboard }] },
    { area: 'manajemen', name: 'Perangkat', icon: Router, items: [
      { to: '/perangkat', label: 'Daftar perangkat', icon: Router }, { to: '/gangguan', label: 'Gangguan', icon: TriangleAlert }, { to: '/tugas', label: 'Tugas', icon: ListTodo }, ...only(admin, { to: '/massal', label: 'Operasi massal', icon: Boxes }),
    ] },
    { area: 'otomasi', name: 'Konfigurasi', icon: SlidersHorizontal, items: [
      { to: '/provision', label: 'Provisioning', icon: FileCog }, { to: '/preset', label: 'Preset', icon: Zap }, ...only(admin, { to: '/firmware', label: 'Firmware', icon: HardDriveDownload }),
    ] },
    ...(admin ? [{ area: 'integrasi', name: 'Bot & AI', icon: Bot, items: [
      { to: '/bot-telegram', label: 'Bot Telegram', icon: Send }, { to: '/asisten-ai', label: 'Asisten AI', icon: Sparkles },
    ] }] : []),
    { area: 'pemeliharaan', name: 'Sistem', icon: Wrench, items: [
      { to: '/pengaturan', label: 'Pengaturan umum', icon: Settings }, ...only(admin, { to: '/pengguna', label: 'Pengguna', icon: Users }), ...only(admin, { to: '/tunnel', label: 'Cloudflare Tunnel', icon: Cloud }),
      { to: '/sistem', label: 'Informasi sistem', icon: Server }, ...only(admin, { to: '/pembaruan', label: 'Pembaruan', icon: ArrowUpCircle }),
    ] },
    { area: 'bantuan', name: 'Bantuan', items: [{ to: '/panduan', label: 'Pusat panduan', icon: BookOpen }] },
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

const OPEN_KEY = 'acs_menu';

/** Submenu yang dibuka pengguna. Bagian halaman aktif selalu dibuka saat pindah ke sana. */
function useOpenGroups(active: string | undefined) {
  const [open, setOpen] = useState<string[]>(() => (storage.get('localStorage', OPEN_KEY) ?? '').split(',').filter(Boolean));
  useEffect(() => { if (active) setOpen((o) => (o.includes(active) ? o : [...o, active])); }, [active]);
  const flip = (area: string) => setOpen((o) => {
    const next = o.includes(area) ? o.filter((a) => a !== area) : [...o, area];
    storage.set('localStorage', OPEN_KEY, next.join(','));
    return next;
  });
  return { open, flip };
}

/** Isi sidebar, dipakai bersama oleh sidebar desktop dan laci di HP. `compact` = hanya ikon. */
export function SidebarBody({ me, compact, logout, toggle, onPick }: { me: Me; compact: boolean; logout: () => void; toggle: ReactNode; onPick?: () => void }) {
  const tip = (label: string) => (compact ? label : undefined);
  const { company, logo } = useBranding();
  const shown = useTrimmed(logo);
  const name = company || 'Native ACS';
  const { pathname } = useLocation();
  const groups = navFor(me);
  const active = groups.find((g) => g.items.some((i) => isAt(i.to, pathname)))?.area;
  const { open, flip } = useOpenGroups(active);
  const item = ({ to, label, icon: Icon }: NavEntry) => (
    <li key={to}><NavLink to={to} end={to === '/'} className="navitem" data-tip={tip(label)} onClick={onPick}><Icon size={19} strokeWidth={1.75} aria-hidden="true" /><span>{label}</span></NavLink></li>
  );
  return (
    <>
      <div className="side-head">
        <NavLink to="/" className={logo ? 'brand stacked' : 'brand'} onClick={onPick} data-tip={tip(name)}>{logo ? <img src={shown} alt="" /> : <Logo />}<span title={name}>{name}</span></NavLink>
        {toggle}
      </div>
      <nav className="side-nav" aria-label="Menu utama">
        {groups.map((g) => {
          const Icon = g.icon;
          // Rel ikon: semua tujuan tampil langsung, tanpa tingkat submenu.
          if (!Icon || compact) return <section key={g.area} aria-label={g.name} data-area={g.area}><ul>{g.items.map(item)}</ul></section>;
          const shown = open.includes(g.area);
          const id = 'menu-' + g.area;
          return (
            <section key={g.area} aria-label={g.name} data-area={g.area}>
              <button type="button" className={'navitem navparent' + (active === g.area ? ' current' : '')} aria-expanded={shown} aria-controls={id} onClick={() => flip(g.area)}>
                <Icon size={19} strokeWidth={1.75} aria-hidden="true" /><span>{g.name}</span><ChevronDown className="chev" size={16} aria-hidden="true" />
              </button>
              <ul id={id} className="subnav" hidden={!shown}>{g.items.map(item)}</ul>
            </section>
          );
        })}
      </nav>
      <div className="side-foot">
        {/* Satu baris: akun, tema, keluar. Di rel ikon ketiganya tersusun ke bawah. */}
        <ul className="side-actions">
          {!me.machine_token && item({ to: '/akun', label: 'Akun saya', icon: UserCog })}
          <li className="side-icon"><ThemeMenu buttonClass="navitem" size={19} tip={compact} /></li>
          <li className="side-icon"><button type="button" className="navitem" aria-label="Keluar" title={compact ? undefined : 'Keluar'} data-tip={tip('Keluar')} onClick={logout}><LogOut size={19} strokeWidth={1.75} aria-hidden="true" /></button></li>
        </ul>
        {!compact && (
          <div className="side-links">
            <a href="https://t.me/+WLSqwbXk59UxM2I1" target="_blank" rel="noopener noreferrer" aria-label="Grup Telegram Salfanet"><Send size={14} aria-hidden="true" />Telegram</a>
            <a href="https://saweria.co/salfanetradius" target="_blank" rel="noopener noreferrer" aria-label="Dukung project lewat Saweria"><Heart size={14} aria-hidden="true" />Saweria</a>
          </div>
        )}
      </div>
    </>
  );
}

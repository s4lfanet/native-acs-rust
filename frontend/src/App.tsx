import { useCallback, useEffect, useState } from 'react';
import { Link, NavLink, Navigate, Route, Routes, useLocation } from 'react-router-dom';
import { AlertTriangle, LayoutDashboard, ListChecks, LogOut, Menu, Moon, PanelLeftClose, PanelLeftOpen, RefreshCw, RefreshCwOff, Router, SlidersHorizontal, Wrench, Zap, Sun, UserCog, Users as UsersIcon, Download, HardDriveUpload, Layers } from 'lucide-react';
import { AUTO_KEY, EXPIRED, api, getToken, setToken, storage } from './api';
import { AskProvider, MeContext } from './ui';
import type { Me, Status } from './types';
import Login from './pages/Login';
import Dashboard from './pages/Dashboard';
import Devices from './pages/Devices';
import Device from './pages/Device';
import Tasks from './pages/Tasks';
import Faults from './pages/Faults';
import Users from './pages/Users';
import Account from './pages/Account';
import Updates from './pages/Updates';
import Provision from './pages/Provision';
import Presets from './pages/Presets';
import Bulk from './pages/Bulk';
import FirmwarePage from './pages/Firmware';
import Settings from './pages/Settings';

const savedTheme = storage.get('localStorage', 'acs_theme');
if (savedTheme) document.documentElement.dataset.theme = savedTheme;

export default function App() {
  const [me, setMe] = useState<Me | null>(null);
  const [checking, setChecking] = useState(Boolean(getToken()));
  const [notice, setNotice] = useState('');

  const enter = useCallback(async () => {
    try {
      setMe(await api<Me>('/auth/me'));
      setNotice('');
    } catch (e) {
      setToken('');
      setNotice((e as Error).message);
    } finally {
      setChecking(false);
    }
  }, []);
  const leave = useCallback((message = '') => { setToken(''); setMe(null); setNotice(message); }, []);

  useEffect(() => { if (getToken()) enter(); }, [enter]);
  useEffect(() => {
    const expired = () => leave('Sesi berakhir, silakan masuk lagi');
    addEventListener(EXPIRED, expired);
    return () => removeEventListener(EXPIRED, expired);
  }, [leave]);

  if (checking) return null;
  if (!me) return <Login notice={notice} onDone={enter} />;
  return (
    <MeContext.Provider value={me}>
      <AskProvider><Shell me={me} leave={leave} /></AskProvider>
    </MeContext.Provider>
  );
}

function Shell({ me, leave }: { me: Me; leave: (m?: string) => void }) {
  const [collapsed, setCollapsed] = useState(storage.get('localStorage', 'acs_side') === 'collapsed');
  const [drawer, setDrawer] = useState(false);
  const [auto, setAuto] = useState(storage.get('localStorage', AUTO_KEY) !== 'off');
  const [version, setVersion] = useState('');
  const { pathname } = useLocation();
  useEffect(() => { setDrawer(false); scrollTo(0, 0); }, [pathname]);
  useEffect(() => { api<Status>('/status').then((s) => setVersion(s.version), () => {}); }, []);

  const groups = [
    { name: 'Pantau', items: [['/', 'Ringkasan', LayoutDashboard], ['/perangkat', 'Perangkat', Router], ['/tugas', 'Tugas', ListChecks], ['/gangguan', 'Gangguan', AlertTriangle]] },
    { name: 'Otomasi', items: [['/provision', 'Provision', Wrench], ['/preset', 'Preset', Zap], ...(me.role === 'admin' ? [['/massal', 'Aksi massal', Layers], ['/firmware', 'Firmware', HardDriveUpload]] : []), ['/pengaturan', 'Pengaturan', SlidersHorizontal]] },
    { name: 'Kelola', items: [...(me.role === 'admin' ? [['/pengguna', 'Pengguna', UsersIcon], ['/pembaruan', 'Pembaruan', Download]] : []), ...(me.machine_token ? [] : [['/akun', 'Akun saya', UserCog]])] },
  ] as { name: string; items: [string, string, typeof Router][] }[];
  const current = groups.flatMap((g) => g.items).find(([to]) => (to === '/' ? pathname === '/' : pathname.startsWith(to)));
  const name = me.machine_token ? 'Token admin' : me.username;

  const toggleSide = () => { setCollapsed(!collapsed); storage.set('localStorage', 'acs_side', collapsed ? 'open' : 'collapsed'); };
  const toggleAuto = () => { setAuto(!auto); storage.set('localStorage', AUTO_KEY, auto ? 'off' : 'on'); };
  const toggleTheme = () => {
    const root = document.documentElement;
    const dark = root.dataset.theme ? root.dataset.theme === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
    root.dataset.theme = dark ? 'light' : 'dark';
    storage.set('localStorage', 'acs_theme', root.dataset.theme);
  };
  const logout = async () => { try { await api('/auth/logout', { method: 'POST' }); } catch { /* token mesin tidak punya sesi */ } leave(); };

  return (
    <div className={'shell' + (collapsed ? ' collapsed' : '') + (drawer ? ' drawer' : '')}>
      <aside className="side">
        <div className="brand"><span className="ferrule" /><span className="label">Native ACS</span></div>
        <nav aria-label="Menu utama">
          {groups.filter((g) => g.items.length).map((g) => (
            <div className="group" key={g.name}>
              <p className="label">{g.name}</p>
              {g.items.map(([to, label, Icon]) => (
                <NavLink key={to} to={to} end={to === '/'} title={label}><Icon size={18} strokeWidth={1.75} /><span className="label">{label}</span></NavLink>
              ))}
            </div>
          ))}
        </nav>
        <div className="account">
          <span className="avatar" aria-hidden="true">{name.slice(0, 1).toUpperCase()}</span>
          <span className="label who"><strong>{name}</strong><small>{me.role}</small></span>
          <button type="button" className="ghost" title="Keluar" aria-label="Keluar" onClick={logout}><LogOut size={18} /></button>
        </div>
      </aside>
      <button type="button" className="scrim" aria-label="Tutup menu" onClick={() => setDrawer(false)} />
      <div className="body">
        <div className="topbar">
          <button type="button" className="btn icon only-mobile" aria-label="Buka menu" onClick={() => setDrawer(true)}><Menu size={18} /></button>
          <button type="button" className="btn icon only-desktop" aria-label={collapsed ? 'Lebarkan menu' : 'Ciutkan menu'} onClick={toggleSide}>{collapsed ? <PanelLeftOpen size={18} /> : <PanelLeftClose size={18} />}</button>
          <span className="crumb">{current?.[1]}</span>
          <span className="mono ver">{version && 'v' + version}</span>
          <button type="button" className="btn icon" aria-pressed={auto} title={auto ? 'Muat ulang otomatis aktif' : 'Muat ulang otomatis mati'} aria-label="Muat ulang otomatis" onClick={toggleAuto}>{auto ? <RefreshCw size={16} /> : <RefreshCwOff size={16} />}</button>
          <button type="button" className="btn icon" title="Ganti tema" aria-label="Ganti tema" onClick={toggleTheme}><Sun size={16} className="when-dark" /><Moon size={16} className="when-light" /></button>
        </div>
        <main>
          {me.default_password && <p className="notice" role="alert">Anda masih memakai kata sandi bawaan. <Link to="/akun">Ganti sekarang</Link></p>}
          <Routes>
            <Route path="/" element={<Dashboard />} />
            <Route path="/perangkat" element={<Devices />} />
            <Route path="/perangkat/:key" element={<Device />} />
            <Route path="/tugas" element={<Tasks />} />
            <Route path="/gangguan" element={<Faults />} />
            <Route path="/provision" element={<Provision />} />
            <Route path="/preset" element={<Presets />} />
            {me.role === 'admin' && <Route path="/massal" element={<Bulk />} />}
            {me.role === 'admin' && <Route path="/firmware" element={<FirmwarePage />} />}
            <Route path="/pengaturan" element={<Settings />} />
            {me.role === 'admin' && <Route path="/pengguna" element={<Users />} />}
            {me.role === 'admin' && <Route path="/pembaruan" element={<Updates />} />}
            {!me.machine_token && <Route path="/akun" element={<Account onChanged={() => leave('Kata sandi diganti, silakan masuk lagi')} />} />}
            <Route path="*" element={<Navigate to="/" replace />} />
          </Routes>
        </main>
      </div>
    </div>
  );
}

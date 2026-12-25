import { useCallback, useEffect, useState } from 'react';
import { AiPage, TelegramPage } from './pages/Bot';
import { Link, Navigate, Route, Routes } from 'react-router-dom';
import { EXPIRED, api, getToken, setToken } from './api';
import { AskProvider, Denied, MeContext } from './ui';
import Shell from './components/Shell';
import type { Me } from './types';
import Login from './pages/Login';
import Dashboard from './pages/Dashboard';
import Devices from './pages/Devices';
import Device from './pages/Device';
import Tasks from './pages/Tasks';
import Faults from './pages/Faults';
import Users from './pages/Users';
import Account from './pages/Account';
import Updates from './pages/Updates';
import Tunnel from './pages/Tunnel';
import Provision from './pages/Provision';
import Presets from './pages/Presets';
import Bulk from './pages/Bulk';
import FirmwarePage from './pages/Firmware';
import Settings from './pages/Settings';
import System from './pages/System';
import GuideCenter from './pages/GuideCenter';

const RETRY_MS = 3000;

export default function App() {
  const [me, setMe] = useState<Me | null>(null);
  const [checking, setChecking] = useState(Boolean(getToken()));
  const [notice, setNotice] = useState('');

  const enter = useCallback(async () => {
    // Hanya token yang ditolak server (401, lihat EXPIRED) yang mengakhiri sesi. Server yang sedang
    // dimulai ulang atau jaringan putus ditunggu.
    setChecking(true);
    while (getToken()) {
      try {
        setMe(await api<Me>('/auth/me'));
        setNotice('');
        break;
      } catch (e) {
        if (!getToken()) break;
        setNotice((e as Error).message);
        await new Promise((done) => setTimeout(done, RETRY_MS));
      }
    }
    setChecking(false);
  }, []);
  const leave = useCallback((message = '') => { setToken(''); setMe(null); setNotice(message); }, []);

  useEffect(() => { if (getToken()) enter(); }, [enter]);
  useEffect(() => {
    const expired = () => leave('Sesi berakhir, silakan masuk lagi');
    addEventListener(EXPIRED, expired);
    return () => removeEventListener(EXPIRED, expired);
  }, [leave]);

  if (checking) {
    return (
      <div className="empty" role="status">
        <p>{notice ? 'Server belum bisa dihubungi, mencoba lagi…' : 'Memeriksa sesi…'}</p>
        {notice && <button type="button" className="btn small" onClick={() => leave()}>Keluar</button>}
      </div>
    );
  }
  if (!me) return <Login notice={notice} onDone={enter} />;
  const admin = me.role === 'admin';
  return (
    <MeContext.Provider value={me}>
      <AskProvider>
        <Shell me={me} leave={leave}>
          {me.default_password && <p className="banner" role="alert">Anda masih memakai kata sandi bawaan. <Link to="/akun">Ganti sekarang</Link></p>}
          <Routes>
            <Route path="/" element={<Dashboard />} />
            <Route path="/perangkat" element={<Devices />} />
            <Route path="/perangkat/:key" element={<Device />} />
            <Route path="/tugas" element={<Tasks />} />
            <Route path="/gangguan" element={<Faults />} />
            <Route path="/provision" element={<Provision />} />
            <Route path="/preset" element={<Presets />} />
            <Route path="/massal" element={admin ? <Bulk /> : <Denied />} />
            <Route path="/firmware" element={admin ? <FirmwarePage /> : <Denied />} />
            <Route path="/pengaturan" element={<Settings />} />
            <Route path="/tunnel" element={admin ? <Tunnel /> : <Denied />} />
            <Route path="/bot-telegram" element={admin ? <TelegramPage /> : <Denied />} />
            <Route path="/asisten-ai" element={admin ? <AiPage /> : <Denied />} />
            <Route path="/sistem" element={<System />} />
            <Route path="/pengguna" element={admin ? <Users /> : <Denied />} />
            <Route path="/pembaruan" element={admin ? <Updates /> : <Denied />} />
            {!me.machine_token && <Route path="/akun" element={<Account onChanged={() => leave('Kata sandi diganti, silakan masuk lagi')} />} />}
            <Route path="/panduan/:topic?" element={<GuideCenter />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Routes>
        </Shell>
      </AskProvider>
    </MeContext.Provider>
  );
}

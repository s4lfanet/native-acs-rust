---
version: alpha
name: Native ACS Nordic Blue
description: Konsol operasional TR-069 untuk teknisi jaringan FTTH. Sidebar navy tua sebagai rangka, biru untuk aksi, permukaan putih yang tenang untuk data.
colors:
  primary: "#2563EB"
  primary-hover: "#1D4ED8"
  primary-active: "#1E40AF"
  primary-soft: "#EFF6FF"
  primary-border: "#BFDBFE"
  on-primary: "#FFFFFF"
  sidebar-bg: "#101C30"
  sidebar-secondary: "#15243B"
  sidebar-hover: "#1B2D49"
  sidebar-active: "#203B65"
  sidebar-indicator: "#60A5FA"
  sidebar-text: "#CBD5E1"
  sidebar-text-active: "#FFFFFF"
  sidebar-muted: "#94A3B8"
  sidebar-border: "#263752"
  background: "#F5F7FA"
  surface: "#FFFFFF"
  surface-secondary: "#F8FAFC"
  surface-hover: "#F1F5F9"
  surface-selected: "#EFF6FF"
  text-primary: "#172033"
  text-secondary: "#475569"
  text-muted: "#5B6B82"
  border: "#E2E8F0"
  border-strong: "#CBD5E1"
  divider: "#E9EEF5"
  success: "#047857"
  success-soft: "#ECFDF5"
  warning: "#B45309"
  warning-soft: "#FFFBEB"
  danger: "#C92A40"
  danger-soft: "#FFF1F2"
  info: "#1D4ED8"
  info-soft: "#EFF6FF"
  chart-up: "#10B981"
  chart-late: "#F59E0B"
  chart-down: "#F43F5E"
  chart-track: "#E9EEF5"
  dark-primary: "#60A5FA"
  dark-primary-hover: "#93C5FD"
  dark-primary-active: "#BFDBFE"
  dark-primary-soft: "#1B355B"
  dark-primary-border: "#2F5688"
  dark-on-primary: "#0B1220"
  dark-sidebar-bg: "#080F1D"
  dark-sidebar-secondary: "#0F1A2C"
  dark-sidebar-hover: "#15243B"
  dark-sidebar-active: "#1C365C"
  dark-sidebar-border: "#1C2A40"
  dark-background: "#0B1220"
  dark-surface: "#111C2E"
  dark-surface-secondary: "#162338"
  dark-surface-hover: "#1C2C45"
  dark-surface-selected: "#1B355B"
  dark-text-primary: "#F1F5F9"
  dark-text-secondary: "#CBD5E1"
  dark-text-muted: "#94A3B8"
  dark-border: "#25344B"
  dark-border-strong: "#3A4D6B"
  dark-divider: "#1F2D43"
  dark-success: "#34D399"
  dark-success-soft: "#0F3130"
  dark-warning: "#FBBF24"
  dark-warning-soft: "#352A17"
  dark-danger: "#FB7185"
  dark-danger-soft: "#3A1C2B"
  dark-info: "#60A5FA"
  dark-info-soft: "#172F52"
  dark-chart-up: "#34D399"
  dark-chart-late: "#FBBF24"
  dark-chart-down: "#FB7185"
  dark-chart-track: "#1F2D43"
typography:
  page-title: { fontFamily: Inter Variable, fontSize: 24px, lineHeight: 32px, fontWeight: 600 }
  page-title-mobile: { fontFamily: Inter Variable, fontSize: 21px, lineHeight: 28px, fontWeight: 600 }
  card-title: { fontFamily: Inter Variable, fontSize: 15px, lineHeight: 22px, fontWeight: 600 }
  sidebar-item: { fontFamily: Inter Variable, fontSize: 14px, lineHeight: 20px, fontWeight: 500 }
  sidebar-group: { fontFamily: Inter Variable, fontSize: 11px, lineHeight: 16px, fontWeight: 600 }
  body: { fontFamily: Inter Variable, fontSize: 14px, lineHeight: 21px, fontWeight: 400 }
  table: { fontFamily: Inter Variable, fontSize: 13px, lineHeight: 20px, fontWeight: 400 }
  button: { fontFamily: Inter Variable, fontSize: 14px, lineHeight: 20px, fontWeight: 500 }
  label: { fontFamily: Inter Variable, fontSize: 13px, lineHeight: 18px, fontWeight: 500 }
  caption: { fontFamily: Inter Variable, fontSize: 12px, lineHeight: 18px, fontWeight: 400 }
  statistic: { fontFamily: Inter Variable, fontSize: 30px, lineHeight: 38px, fontWeight: 600 }
  statistic-mobile: { fontFamily: Inter Variable, fontSize: 24px, lineHeight: 32px, fontWeight: 600 }
  technical: { fontFamily: IBM Plex Mono, fontSize: 13px, lineHeight: 20px, fontWeight: 400 }
rounded:
  control: 6px
  button: 8px
  panel: 10px
  modal: 12px
spacing:
  "1": 4px
  "2": 8px
  "3": 12px
  "4": 16px
  "5": 20px
  "6": 24px
  "8": 32px
components:
  page: { backgroundColor: "{colors.background}", textColor: "{colors.text-primary}" }
  sidebar: { backgroundColor: "{colors.sidebar-bg}", textColor: "{colors.sidebar-text}", width: 248px }
  sidebar-item-active: { backgroundColor: "{colors.sidebar-active}", textColor: "{colors.sidebar-text-active}", rounded: "{rounded.button}", height: 42px }
  topbar: { backgroundColor: "{colors.surface}", textColor: "{colors.text-primary}", height: 64px }
  panel: { backgroundColor: "{colors.surface}", rounded: "{rounded.panel}", padding: "{spacing.5}" }
  button-primary: { backgroundColor: "{colors.primary}", textColor: "{colors.on-primary}", rounded: "{rounded.button}", height: 36px }
  button-primary-hover: { backgroundColor: "{colors.primary-hover}", textColor: "{colors.on-primary}" }
  badge-success: { backgroundColor: "{colors.success-soft}", textColor: "{colors.success}", rounded: "{rounded.control}" }
  badge-warning: { backgroundColor: "{colors.warning-soft}", textColor: "{colors.warning}", rounded: "{rounded.control}" }
  badge-danger: { backgroundColor: "{colors.danger-soft}", textColor: "{colors.danger}", rounded: "{rounded.control}" }
---

## Overview

Alat kerja teknisi dan admin jaringan yang dibuka 8 sampai 12 jam di meja NOC dan sebentar-sebentar di HP di lapangan. Karakter: tenang, teliti, padat informasi.

Satu bidang berwarna kuat per layar: sidebar navy. Isi halaman netral supaya data yang terbaca. Tanda khasnya lambang satu serat bercabang ke tiga ONT, dan jalur ACS, OLT, splitter, ONT di halaman masuk.

Nilai token ada di `frontend/src/styles/tokens.css` (terang) dan `themes.css` (gelap). Ubah bersama berkas ini.

## Colors

- `sidebar-*` hanya untuk sidebar, laci menu, sisi kiri halaman masuk, tooltip, dan toast.
- `primary` untuk satu aksi utama, tautan, fokus, dan pilihan aktif.
- `success`, `warning`, `danger`, `info` hanya untuk status dan selalu bersama teks. Bentuk tandanya juga berbeda: bulat, belah ketupat, kotak.
- Aktif = success. Terlambat dan Antre = warning. Berjalan dan Menunggu transfer = info. Offline, Gagal, Tidak pasti = danger. Tidak diketahui = netral. Offline tidak boleh disebut LOS tanpa bukti optik.
- `chart-*` hanya untuk donat, batang sebaran, dan tanda di sampingnya.
- Mode gelap (Deep Midnight Blue) tanpa hitam murni; kedalaman dari tingkat permukaan dan garis tipis.
- `text-muted` terang digelapkan dari usulan #64748B ke #5B6B82 karena nilai aslinya hanya 4,3 sampai 4,4:1 di atas latar dan baris tersorot. Semua pasangan teks yang dipakai kini minimal 4,5:1.

## Typography

Inter Variable untuk antarmuka. IBM Plex Mono untuk serial, IP, MAC, versi, path dan nilai parameter, kode fault, dan log. Angka memakai tabular-nums. Huruf kalimat di mana-mana, termasuk label grup menu.

Inter dibawa di dalam `app.js` dan didaftarkan dari memori (`font.ts`): server hanya menyajikan nama berkas font yang sudah ditanam, dan CSP menolak font `data:`. Bila gagal, IBM Plex Sans dipakai. Kedua font berlisensi OFL 1.1, lihat `frontend/licenses/`. Tanpa CDN.

## Layout

Sidebar tetap di kiri, bilah atas 64px yang menempel, lalu area kerja selebar maksimum 1680px dengan jarak tepi 24 sampai 32px. Semua jarak kelipatan 4px.

Bentuk isi mengikuti **lebar area kerja** (container query `main`), karena sidebar bisa terbuka atau tertutup:

| Lebar area kerja | Perilaku |
|---|---|
| < 460px | saringan status 2×2, donat di atas legenda |
| < 720px | tabel menjadi daftar, tab menjadi pilihan tarik-turun |
| < 760px | statistik 2×2, parameter satu kolom dengan tombol kembali |
| < 900 / 1040px | kolom WiFi, lalu Menyala, disembunyikan dari tabel perangkat |
| ≥ 960px | dasbor dua kolom, navigasi pengaturan di samping |
| ≥ 1000px | parameter tiga panel: pohon, isi, rincian |

| Lebar layar | Sidebar |
|---|---|
| ≥ 1200px | terbuka 248px |
| 1024 sampai 1199px | rel ikon 72px, bisa dibuka |
| 768 sampai 1023px | rel ikon 72px, tombolnya membuka laci |
| < 768px | laci `min(288px, 88vw)`, sasaran sentuh 44px, isian 16px |

Pilihan buka atau ciut disimpan dan mengalahkan bawaan di atas 1024px.

## Navigation

- Grup: Ringkasan, Manajemen, Otomasi, Pemeliharaan, Administrasi. Menu mengikuti peran pengguna.
- Menu aktif: latar `sidebar-active`, ikon `sidebar-indicator`, garis 3px di kiri.
- Saat ciut: hanya ikon, dengan tooltip saat disorot atau difokus. Nama tetap dibaca pembaca layar.
- Menu bergulir sendiri; Akun, Tema, dan Keluar tetap di bawah. Di layar setinggi 480px atau kurang seluruh sidebar bergulir.
- Laci memakai `<dialog>`: fokus terkurung, Escape dan klik latar menutup, fokus kembali ke tombol pembuka.
- Bilah atas: lokasi halaman, waktu data terakhir, muat ulang otomatis, muat ulang, menu pengguna. Di HP nama halaman pindah ke sini.

## Elevation & Depth

Panel memakai garis 1px tanpa bayangan. Bayangan hanya untuk menu, modal, dan toast.

## Shapes

Kontrol 6px, tombol dan isian 8px, panel 10px, modal 12px. Tidak ada bentuk pil.

## Data visualization

Hanya donat status perangkat, digambar dengan SVG. Angka dan arti tiap status selalu tertulis di sampingnya. Jangan membuat grafik tren sebelum ada data riwayat.

## Motion

120ms untuk sorot, 180ms untuk menu, modal, dan laci. Gerak hanya menjawab tindakan pengguna; lebar sidebar berubah langsung supaya tabel tidak dihitung ulang tiap bingkai. Kerangka muat berdenyut beberapa kali lalu diam. Semua mati saat `prefers-reduced-motion`.

## Accessibility

Target WCAG 2.2 AA: fokus terlihat, nama pada semua tombol ikon, warna tidak pernah satu-satunya penanda, bisa dipakai pada zoom 200%. Penyegaran otomatis berhenti selama pengguna mengetik atau dialog terbuka.

## Voice

Bahasa Indonesia yang lugas. Tombol menyebut hasilnya ("Kirim 2 perubahan"). Pesan gagal menyebut apa yang gagal dan data mana yang masih tampil. Kegagalan API tidak pernah ditampilkan sebagai nol perangkat.

## Components

`frontend/src/components/`: Shell, Sidebar, Menu, ThemeMenu, Tooltip, Tabs, Copy (Copyable, Toast), ParamExplorer. `ui.tsx`: PageHead, Card, Field, Badge, DeviceTable, DeviceMenu, Pager, Loading, Empty, Denied, Stale, dialog konfirmasi.

- Aksi per baris masuk ke menu tiga titik.
- Aksi berisiko dipisahkan dan selalu lewat dialog yang menyebut targetnya.

## Do's and Don'ts

- Lakukan: tambah token baru di CSS dan di sini, bukan menulis warna langsung di komponen.
- Lakukan: pakai `data-tip` untuk tooltip, dan `aria-label` untuk namanya.
- Jangan: gradien, glassmorphism, neon, emoji sebagai ikon, dekorasi tanpa fungsi, kartu di dalam kartu, grafik atau angka karangan.
- Jangan: menambah berkas aset baru; binari hanya menyajikan `app.js`, `index.css`, dan font yang sudah terdaftar.

Proses desain mengacu pada [unslop](https://github.com/heydamir/unslop) oleh Damir Sokolovsky (CC BY 4.0) dan format [DESIGN.md](https://github.com/google-labs-code/design.md).

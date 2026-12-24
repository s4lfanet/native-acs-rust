---
version: alpha
name: Native ACS Serat
description: Konsol operasional TR-069 untuk teknisi jaringan FTTH. Rangka putih, tiap bagian menu punya warnanya sendiri, warna status tidak dipakai untuk hal lain.
colors:
  primary: "#1F5FD6"
  primary-hover: "#1A50B8"
  primary-active: "#154196"
  primary-soft: "#EBF2FE"
  primary-border: "#BCD2F8"
  on-primary: "#FFF"
  sidebar-bg: "#FFF"
  sidebar-hover: "#F1F3F6"
  sidebar-text: "#3C4656"
  sidebar-text-active: "#141A24"
  sidebar-muted: "#626D7E"
  sidebar-border: "#E3E7ED"
  inverse-bg: "#161B24"
  inverse-secondary: "#212836"
  inverse-text: "#E6E9EF"
  inverse-strong: "#FFF"
  inverse-muted: "#9AA5B6"
  inverse-border: "#313A4A"
  inverse-accent: "#6EA8FE"
  background: "#F4F5F7"
  surface: "#FFF"
  surface-secondary: "#F8F9FB"
  surface-hover: "#F1F3F6"
  text-primary: "#141A24"
  text-secondary: "#465063"
  text-muted: "#5D687A"
  border: "#E3E7ED"
  border-strong: "#CBD2DC"
  divider: "#EAEDF2"
  success: "#04704F"
  success-soft: "#E5F7EF"
  warning: "#9A4D08"
  warning-soft: "#FDF2DF"
  danger: "#C0253B"
  danger-soft: "#FDECEE"
  info: "#1A55BD"
  info-soft: "#EBF2FE"
  chart-up: "#12A877"
  chart-late: "#E8960C"
  chart-down: "#E5425A"
  chart-track: "#EAEDF2"
  dark-primary: "#6EA8FE"
  dark-primary-hover: "#93BFFF"
  dark-primary-active: "#B6D3FF"
  dark-primary-soft: "#16263F"
  dark-primary-border: "#2C4A78"
  dark-on-primary: "#0D1117"
  dark-sidebar-bg: "#10141B"
  dark-sidebar-hover: "#1B212B"
  dark-sidebar-text: "#C3CBD8"
  dark-sidebar-text-active: "#F0F3F8"
  dark-sidebar-muted: "#909BAC"
  dark-sidebar-border: "#252D39"
  dark-inverse-bg: "#232A36"
  dark-inverse-secondary: "#2C3442"
  dark-inverse-border: "#3B4556"
  dark-background: "#0D1117"
  dark-surface: "#151A22"
  dark-surface-secondary: "#1A202A"
  dark-surface-hover: "#202733"
  dark-text-primary: "#EEF1F6"
  dark-text-secondary: "#C3CBD8"
  dark-text-muted: "#909BAC"
  dark-border: "#29313E"
  dark-border-strong: "#414C5D"
  dark-divider: "#222A35"
  dark-success: "#3FD29C"
  dark-success-soft: "#10302A"
  dark-warning: "#F5B944"
  dark-warning-soft: "#33280F"
  dark-danger: "#FF7A8A"
  dark-danger-soft: "#3A1A22"
  dark-info: "#6EA8FE"
  dark-info-soft: "#16263F"
  dark-chart-up: "#3FD29C"
  dark-chart-late: "#F5B944"
  dark-chart-down: "#FF7A8A"
  dark-chart-track: "#222A35"
  area-ringkasan: "#1F5FD6"
  area-manajemen: "#0B7285"
  area-otomasi: "#9C2C77"
  area-pemeliharaan: "#4C45C2"
  area-administrasi: "#46566D"
typography:
  page-title: { fontFamily: Inter Variable, fontSize: 24px, lineHeight: 32px, fontWeight: 600 }
  page-title-mobile: { fontFamily: Inter Variable, fontSize: 21px, lineHeight: 28px, fontWeight: 600 }
  card-title: { fontFamily: Inter Variable, fontSize: 15px, lineHeight: 22px, fontWeight: 600 }
  sidebar-item: { fontFamily: Inter Variable, fontSize: 14px, lineHeight: 20px, fontWeight: 500 }
  sidebar-parent: { fontFamily: Inter Variable, fontSize: 14px, lineHeight: 20px, fontWeight: 600 }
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
  panel: 12px
  modal: 14px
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
  sidebar-item-active: { backgroundColor: "{colors.primary-soft}", textColor: "{colors.sidebar-text-active}", rounded: "{rounded.button}", height: 42px }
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

Rangka putih (grafit di mode gelap). Warna menandai posisi: tiap bagian menu punya satu warna, seperti warna tube pada kabel serat. Tanda khasnya lambang satu serat bercabang ke tiga ONT, dan jalur ACS, OLT, splitter, ONT di halaman masuk.

Nilai token ada di `frontend/src/styles/tokens.css` (terang) dan `themes.css` (gelap). Ubah bersama berkas ini.

## Colors

- Warna bagian (`data-area` di `<html>`): Ringkasan biru, Manajemen teal, Otomasi plum, Pemeliharaan indigo, Administrasi slate. `primary` selalu berarti warna bagian yang sedang dibuka.
- Warna bagian dipakai untuk ikon halaman, ikon menu, aksi utama, tautan, fokus, pilihan aktif, kepala tabel, dan penanda judul panel. Tidak ada bagian yang memakai hijau, kuning, atau merah.
- `inverse-*` hanya untuk sisi kiri halaman masuk, tooltip, dan toast.
- `success`, `warning`, `danger`, `info` hanya untuk status dan selalu bersama teks. Bentuk tandanya juga berbeda: bulat, belah ketupat, kotak.
- Aktif = success. Terlambat dan Antre = warning. Berjalan dan Menunggu transfer = info. Offline, Gagal, Tidak pasti = danger. Tidak diketahui = netral. Offline tidak boleh disebut LOS tanpa bukti optik.
- `chart-*` hanya untuk donat, batang sebaran, dan tanda di sampingnya.
- Mode gelap (grafit) tanpa hitam murni; kedalaman dari tingkat permukaan dan garis tipis.
- Semua pasangan teks yang dipakai minimal 4,5:1, di kelima warna bagian, terang dan gelap.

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
- Menu aktif: latar `primary-soft` dan garis 3px di kiri, dalam warna bagiannya.
- Saat ciut: hanya ikon, dengan tooltip saat disorot atau difokus. Nama tetap dibaca pembaca layar.
- Selain Dashboard, menu berupa kelompok yang bisa dibuka-tutup (Perangkat, Otomasi, Sistem, Pengaturan); kelompok halaman aktif terbuka sendiri dan pilihan diingat di browser. Di rel ikon semua tujuan tampil langsung.
- Isi panduan ada di `frontend/src/guide/content.ts`. Bila label tombol, kolom, atau batas nilai berubah, ubah juga di sana. Halaman baru wajib punya topik dengan `route`-nya.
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

Referensi arah warna: [Tabler](https://github.com/tabler/tabler) (terang), [Primer](https://github.com/primer/primitives) (gelap), dan cara Grafana menyimpan warna jenuh untuk data. Tidak ada kode atau aset yang disalin.

Proses desain mengacu pada [unslop](https://github.com/heydamir/unslop) oleh Damir Sokolovsky (CC BY 4.0) dan format [DESIGN.md](https://github.com/google-labs-code/design.md).

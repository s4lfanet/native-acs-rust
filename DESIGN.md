---
version: alpha
name: Native ACS Ocean Teal
description: Konsol operasional TR-069 untuk teknisi jaringan FTTH. Biru laut dalam untuk navigasi dan kesehatan jaringan, teal untuk aksi, permukaan terang yang tenang untuk data.
colors:
  primary: "#007C78"
  primary-hover: "#006864"
  primary-active: "#005753"
  primary-soft: "#E1F5F1"
  on-primary: "#FFFFFF"
  ocean: "#083747"
  ocean-secondary: "#0B4657"
  ocean-active: "#205564"
  on-ocean: "#FFFFFF"
  on-ocean-muted: "#B9D5DA"
  accent: "#66E7C9"
  accent-soft: "#DDF8F1"
  late-on-ocean: "#FFC37F"
  down-on-ocean: "#FF8496"
  background: "#EFF5F6"
  surface: "#FFFFFF"
  surface-secondary: "#F6FAFB"
  surface-hover: "#EDF6F7"
  text-primary: "#102F3B"
  text-secondary: "#526E78"
  text-muted: "#56707B"
  border: "#D8E6E8"
  divider: "#E5EEF0"
  success: "#007969"
  success-soft: "#E1F5EF"
  warning: "#995400"
  warning-soft: "#FFF2DC"
  danger: "#B83A4C"
  danger-soft: "#FDECEF"
  info: "#1769AA"
  info-soft: "#EAF4FF"
  dark-background: "#071E29"
  dark-surface: "#102E3A"
  dark-surface-secondary: "#153845"
  dark-surface-hover: "#1A414E"
  dark-primary: "#6FE2D7"
  dark-primary-hover: "#8DEDE2"
  dark-on-primary: "#07332F"
  dark-ocean: "#0C2B37"
  dark-text-primary: "#EDFAFA"
  dark-text-secondary: "#ADCAD0"
  dark-text-muted: "#91B2BA"
  dark-border: "#244853"
  dark-divider: "#21414C"
  dark-success: "#60E1C4"
  dark-warning: "#FFC375"
  dark-danger: "#FF939B"
  dark-info: "#82C5FF"
typography:
  page-title: { fontFamily: IBM Plex Sans, fontSize: 26px, lineHeight: 34px, fontWeight: 600 }
  page-title-mobile: { fontFamily: IBM Plex Sans, fontSize: 22px, lineHeight: 30px, fontWeight: 600 }
  section-title: { fontFamily: IBM Plex Sans, fontSize: 18px, lineHeight: 26px, fontWeight: 600 }
  card-title: { fontFamily: IBM Plex Sans, fontSize: 15px, lineHeight: 22px, fontWeight: 600 }
  body: { fontFamily: IBM Plex Sans, fontSize: 14px, lineHeight: 21px, fontWeight: 400 }
  table: { fontFamily: IBM Plex Sans, fontSize: 13px, lineHeight: 20px }
  label: { fontFamily: IBM Plex Sans, fontSize: 13px, lineHeight: 18px, fontWeight: 500 }
  caption: { fontFamily: IBM Plex Sans, fontSize: 12px, lineHeight: 18px }
  statistic: { fontFamily: IBM Plex Sans, fontSize: 32px, lineHeight: 40px, fontWeight: 600, fontFeature: tnum }
  technical: { fontFamily: IBM Plex Mono, fontSize: 13px, lineHeight: 20px }
rounded:
  control: 6px
  button: 8px
  input: 9px
  menu: 10px
  panel: 14px
  modal: 16px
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
  topnav: { backgroundColor: "{colors.ocean}", textColor: "{colors.on-ocean}", height: 56px }
  health-panel: { backgroundColor: "{colors.ocean}", textColor: "{colors.on-ocean}", rounded: "{rounded.panel}" }
  panel: { backgroundColor: "{colors.surface}", rounded: "{rounded.panel}", padding: "{spacing.5}" }
  button-primary: { backgroundColor: "{colors.primary}", textColor: "{colors.on-primary}", rounded: "{rounded.button}", height: 36px }
  button-primary-hover: { backgroundColor: "{colors.primary-hover}" }
  badge-success: { backgroundColor: "{colors.success-soft}", textColor: "{colors.success}", rounded: "{rounded.control}" }
  badge-warning: { backgroundColor: "{colors.warning-soft}", textColor: "{colors.warning}", rounded: "{rounded.control}" }
  badge-danger: { backgroundColor: "{colors.danger-soft}", textColor: "{colors.danger}", rounded: "{rounded.control}" }
---

## Overview

Alat kerja untuk teknisi dan admin jaringan yang membukanya berkali-kali sehari, di meja NOC maupun di HP di lapangan. Karakter: tenang, teliti, padat informasi. Dunianya jaringan serat optik: satu warna laut dalam sebagai rangka, teal sebagai sinyal aksi.

Satu elemen berwarna kuat per layar: panel kesehatan jaringan di Ringkasan. Selebihnya permukaan netral agar data yang terbaca. Tanda khasnya lambang serat bercabang (OLT ke tiga ONT).

Sumber token ada di `frontend/src/styles/tokens.css`. Ubah keduanya bersamaan.

## Colors

- `ocean` hanya untuk navigasi atas, laci menu, halaman masuk, panel kesehatan, dan toast.
- `primary` untuk satu aksi utama, tautan, fokus, dan pilihan aktif.
- `success`, `warning`, `danger`, `info` hanya untuk status, selalu bersama teks. Bentuk titik juga berbeda (bulat, belah ketupat, kotak).
- Status: Aktif = success; Lama diam dan Antre = warning; Berjalan dan Menunggu transfer = info; Offline, Gagal, Tidak pasti = danger. Offline tidak boleh disebut LOS tanpa bukti optik.
- Mode gelap (Deep Marine) memakai token `dark-*`: tanpa hitam murni, kedalaman dari tingkat permukaan dan garis tipis.
- Dua nilai digelapkan dari usulan awal agar lolos kontras 4,5:1: `text-muted` (#607984 ke #56707B) dan `danger` (#C23F51 ke #B83A4C).

## Typography

IBM Plex Sans untuk antarmuka, IBM Plex Mono untuk serial, MAC, IP, path parameter, versi, dan nilai teknis. Angka memakai tabular-nums. Huruf kalimat, bukan huruf besar semua. Font disertakan di dalam binari.

## Layout

Kelipatan 4px. Lebar isi maksimum 1440px. Ringkasan memakai dua kolom (2:1) di atas 1100px.

| Lebar | Perilaku |
|---|---|
| < 340px | nama merek disembunyikan, lambang tetap |
| < 768px | tabel menjadi daftar, sasaran sentuh 44px, isian 16px |
| < 901px | pohon parameter diganti breadcrumb |
| < 1024px | navigasi menjadi laci |
| ≥ 1024px | navigasi atas horizontal dengan menu Operasional, Provisioning, Sistem |

## Elevation & Depth

Panel memakai garis 1px tanpa bayangan. Bayangan hanya untuk menu, modal, laci, dan toast.

## Shapes

Kontrol 6px, tombol 8px, isian 9px, menu 10px, panel 14px, modal 16px. Tidak ada bentuk pil.

## Motion & Micro-interaction

120ms untuk hover, 180ms untuk modal, 240ms untuk laci. Gerak hanya menjawab tindakan pengguna. Kerangka muat berdenyut terbatas lalu diam. Semua mati saat `prefers-reduced-motion`.

## Voice & Content Strategy

Bahasa Indonesia yang lugas. Tombol menyebut hasilnya (“Kirim 2 perubahan”). Pesan gagal menyebut apa yang gagal dan data mana yang masih tampil. Tidak ada angka atau status karangan.

## Components

Ada di `frontend/src/components/` dan `ui.tsx`: Shell, Menu, ThemeMenu, Tabs, Copyable, Toast, ParamExplorer, Card (panel), DeviceTable, Badge, Pager, Loading, Empty, Stale, dialog konfirmasi.

- Menu baris: satu tombol “Aksi”, bukan deretan tombol.
- Aksi berisiko dipisahkan dan selalu lewat dialog yang menyebut targetnya.
- Muat ulang latar yang gagal menampilkan spanduk; data lama tetap ada.

## Do's and Don'ts

- Lakukan: tambah token baru di `tokens.css` dan di sini, bukan menulis warna langsung di komponen.
- Lakukan: beri nama aksesibel pada tombol ikon.
- Jangan: gradien, glassmorphism, neon, emoji sebagai ikon, kartu untuk segalanya, grafik tanpa data nyata.
- Jangan: menambah berkas aset baru tanpa mendaftarkannya di server; binari hanya menyajikan `app.js`, `index.css`, dan font.

Proses desain mengacu pada [unslop](https://github.com/heydamir/unslop) oleh Damir Sokolovsky (CC BY 4.0) dan format [DESIGN.md](https://github.com/google-labs-code/design.md).

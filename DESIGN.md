---
version: alpha
name: Native ACS
description: Web admin TR-069 untuk teknisi ISP. Padat, tegas, terbaca di HP saat di lapangan.
colors:
  primary: "#171717"
  secondary: "#4f4f4c"
  tertiary: "#f2c200"
  neutral: "#f4f4f3"
  surface: "#ffffff"
  on-accent: "#1b1600"
  up: "#157a3c"
  late: "#8f5b00"
  down: "#c22b2f"
typography:
  h1:
    fontFamily: IBM Plex Sans
    fontSize: 20px
    fontWeight: 600
    lineHeight: 28px
  body-md:
    fontFamily: IBM Plex Sans
    fontSize: 14px
    fontWeight: 400
    lineHeight: 21px
  data:
    fontFamily: IBM Plex Mono
    fontSize: 13px
    fontWeight: 400
    lineHeight: 20px
rounded:
  sm: 6px
  md: 12px
spacing:
  xs: 4px
  sm: 8px
  md: 16px
  lg: 24px
components:
  page:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.primary}"
  panel:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.secondary}"
    rounded: "{rounded.md}"
    padding: 16px
  button-primary:
    backgroundColor: "{colors.tertiary}"
    textColor: "{colors.on-accent}"
    rounded: "{rounded.sm}"
    height: 36px
  state-up:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.up}"
  state-late:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.late}"
  state-down:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.down}"
---

## Overview

Produk: melihat modem mana yang masih melapor dan mengirim perubahan ke modem. Dunia: ruang NOC dan label patch panel.
Satu elemen menonjol per layar: bar kondisi armada di Ringkasan. Penanda khas: ferrule kuning di samping nama produk dan di menu aktif.

## Colors

Permukaan netral. `tertiary` (kuning patch cord) hanya untuk aksi utama dan posisi aktif. `up`, `late`, `down` hanya untuk status, selalu disertai teks.
Mode gelap mengikuti perangkat dan bisa diubah; nilainya ada di `frontend/src/styles.css`.

## Typography

Dua keluarga: sans untuk antarmuka, mono untuk serial, IP, path, dan angka. IBM Plex ikut dibundel (lisensi OFL), tanpa unduhan dari luar.
Bobot 400 sampai 600. Tanpa label huruf kapital semua.

## Layout

Sidebar grafit 248px di kiri (bisa diciutkan ke 72px; di HP menjadi laci), bilah atas 64px, isi maksimum 1280px. Sudut 12px untuk kartu, 8px untuk kontrol.
Data berbentuk tabel; di HP setiap baris menjadi daftar berlabel. Halaman masuk dibagi dua: gambar jalur fiber (OLT, splitter, ONT) dan formulir.

## Components

Konfirmasi dan input sandi memakai `<dialog>`, bukan `confirm()` atau `prompt()`. Setiap input punya label. Baris yang bisa diklik adalah tautan.

## Do's and Don'ts

- Jangan pakai gradien, glow, emoji, atau animasi berulang.
- Jangan memakai warna tanpa arti.
- Jangan memotong data tanpa menyebut jumlahnya.
- Jangan memuat ulang halaman saat pengguna sedang mengisi.

Proses desain mengacu pada [unslop](https://github.com/heydamir/unslop) oleh Damir Sokolovsky (CC BY 4.0) dan format [DESIGN.md](https://github.com/google-labs-code/design.md).

# Audit UI Native ACS (dasar: v0.18.0, Ocean Teal)

## Halaman dan fitur

| Rute | Halaman | Fitur | Akses |
|---|---|---|---|
| (tanpa sesi) | Masuk | akun; token hanya di mode terpadu | publik |
| `/` | Dashboard | jumlah per status, tugas, gangguan, modem yang ditolak, perangkat bermasalah, status layanan | semua |
| `/perangkat` | Perangkat | cari, saring status dan tag, urutkan, menu baris, halaman | semua |
| `/perangkat/:key` | Detail | Ringkasan, Konfigurasi (WAN, WiFi, LAN, admin, manajemen, klien), Parameter, Diagnostik, Otomasi, Tugas & gangguan, Pemeliharaan | operator ubah; WAN dan pemeliharaan admin |
| `/tugas`, `/gangguan` | Tugas, Gangguan | saring status atau kode, batalkan antrean, hasil lengkap | semua |
| `/provision`, `/preset` | Provisioning, Preset | daftar, editor, pratinjau, pulihkan bawaan | admin mengubah |
| `/massal`, `/firmware` | Operasi massal, Firmware | pratinjau target, jalankan, riwayat, unggah, hapus | admin |
| `/sistem` | Informasi sistem | CPU, RAM, disk, database, pekerjaan terjadwal | semua |
| `/pengaturan` | Pengaturan | URL ACS, akun modem, NBI, parameter virtual, impor | admin mengubah |
| `/pengguna`, `/pembaruan`, `/akun` | Pengguna, Pembaruan, Akun saya | peran, sandi, versi | admin / pemilik akun |

Dialog: satu dialog konfirmasi bersama (`useAsk`), termasuk isian sandi. `AGENTS.md`, `components/ui`, dan lint frontend tidak ada di repo.

## Temuan

- **Navigasi:** 9 dari 11 menu tersembunyi di balik dropdown; butuh dua klik dan tidak terlihat posisi saat ini.
- **Dasbor:** panel laut tua besar mendominasi; total perangkat tidak punya angka sendiri; tabel bermasalah berdesakan di kolom dua pertiga.
- **Muat ulang:** tombolnya ada di sebagian halaman saja, di tempat berbeda.
- **Tab:** 7 tab detail harus digeser ke samping di HP. Saringan status memakai gaya tab yang sama dengan navigasi.
- **Parameter:** rincian mendorong daftar ke bawah, jadi posisi hilang; di HP rincian dan daftar bertumpuk.
- **Responsif:** titik ganti mengikuti lebar layar, tidak cocok bila sidebar bisa dibuka dan ditutup.
- **Akses ditolak:** halaman admin melempar viewer ke Beranda tanpa penjelasan.
- **CSS:** `.menu-list` punya dua cara penempatan, `.menu.right` dan `.table tr.selected` tidak terpakai.
- **Mode gelap:** pilihan gelap di perangkat bermode terang sempat bisa berkedip terang.

## Potensi regresi yang dijaga

Izin per peran, dialog konfirmasi, jeda muat ulang saat mengisi, saringan dan gulir daftar, nama berkas build tetap karena ditanam Rust, CSP `script-src 'self'` dan `style-src 'self'`.

## Referensi

Isi repo unslop dan DESIGN.md dibaca. Linear, Cloudflare, UniFi, Grafana, Vercel, Carbon, dan Refactoring UI dipakai dari pengetahuan umum; tidak dibuka dan tidak ada yang disalin.

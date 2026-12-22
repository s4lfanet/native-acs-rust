# Audit UI Native ACS (dasar: v0.14.0)

## Halaman dan fitur

| Rute | Halaman | Fitur | Akses |
|---|---|---|---|
| (tanpa sesi) | Masuk | akun; token hanya di mode terpadu | publik |
| `/` | Ringkasan | hitungan aktif/lama diam/offline, tugas antre, modem perlu dicek, gangguan, status layanan | semua |
| `/perangkat` | Perangkat | cari, saring status dan tag, halaman | semua |
| `/perangkat/:key` | Detail | info, tag, kondisi layanan, konfigurasi, workflow, port forwarding, pemeliharaan, aksi, diagnostik, tugas, parameter | operator ubah; pemeliharaan admin |
| `/tugas` | Tugas | saring status, batalkan antrean | semua |
| `/gangguan` | Gangguan | saring kode fault | semua |
| `/provision`, `/preset` | Aturan dan preset | daftar, editor, pratinjau | admin mengubah |
| `/massal`, `/firmware` | Aksi massal, firmware | unggah, pratinjau, jalankan | admin |
| `/pengaturan` | Pengaturan | URL ACS, NBI, parameter virtual, impor | admin mengubah |
| `/pengguna`, `/pembaruan`, `/akun` | Sistem | akun, pembaruan, ganti sandi | admin / pemilik akun |

Komponen bersama (`ui.tsx`): PageHead, Card, Field, Badge, Time, Empty, Loading, DeviceTable, Pager, dialog konfirmasi. Folder `components/`, `ui/`, dan `api/` tidak ada.

## Temuan

- **Hierarki:** halaman detail menumpuk 10 kartu tanpa pengelompokan; aksi berisiko (reboot, factory reset) berada di tengah gulungan. Provision dan Preset memakai satu kartu besar per baris.
- **Parameter:** daftar datar 100 baris per halaman, tanpa pohon, tanpa salin path.
- **Duplikasi:** dua gaya tab (`.tabs a`, `.tabs button`), tiga pola baris daftar (`.fw`, `.run`, `.feed`), blok warna gelap ditulis dua kali.
- **CSS:** satu berkas 179 baris padat; aturan tambahan di bawah menimpa aturan di atas (`.facts small`, `h3`, `.tabs button`).
- **Responsif:** tombol 32–40px di HP (di bawah 44px); tabel parameter sangat panjang di HP.
- **Mode gelap:** tidak ada pilihan "ikuti sistem" setelah pengguna pernah mengganti tema.
- **Aksesibilitas:** laci menu bukan dialog (fokus tidak terkurung, Escape tidak menutup); baris tabel hanya bisa diklik dengan tetikus selain tautan serial.
- **Status data:** penyegaran yang gagal tidak diberi tahu; data lama tetap tampil seolah baru.
- **Tipografi:** angka statistik 36px; judul 24px sama untuk HP dan desktop.
- **Kembali dari detail:** saringan dan posisi gulir daftar perangkat hilang.

## Potensi regresi yang dijaga

Izin per peran, dialog konfirmasi, jeda muat ulang saat pengguna mengisi, nama berkas build tetap (`app.js`, `index.css`, font) karena ditanam Rust, CSP `script-src 'self'`.

## Referensi

`DESIGN-Ocean.md`, `Native-ACS-Ocean.html`, dan `Ocean-*.png` **tidak tersedia** di repo maupun lampiran, jadi arah visual mengikuti token di permintaan. Format DESIGN.md dan unslop dibaca dari repo aslinya; Carbon, Linear, Grafana, Vercel, dan Refactoring UI dipakai dari pengetahuan umum, tidak disalin.

## Ukuran build sebelum redesign

`app.js` 347.784 B, `index.css` 16.969 B.

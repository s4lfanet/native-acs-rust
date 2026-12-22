# Ringkasan redesign Ocean Teal

## Yang berubah

- Tema grafit-kuning diganti Ocean Teal terang dan gelap (Deep Marine), dengan pilihan Terang, Gelap, Ikuti sistem.
- Sidebar diganti navigasi atas; laci menu di bawah 1024px.
- Ringkasan: panel kesehatan dengan donat, angka yang bisa diklik, waktu pembaruan, muat ulang manual.
- Perangkat: menu aksi per baris, salin serial/IP/MAC, reset saringan, saringan dan posisi gulir kembali setelah dari detail, daftar adaptif di HP.
- Detail perangkat: tab Ringkasan, Konfigurasi, Parameter, Diagnostik, Otomasi, Tugas & gangguan, Pemeliharaan.
- Parameter: pohon dan rincian di desktop, breadcrumb di HP, salin path, baca ulang dari modem.
- Tugas: waktu selesai dan hasil; antre diberi keterangan menunggu modem.
- Provision dan Preset: satu daftar, editor di dalam baris.
- Keadaan muat, kosong, gagal, dan data lama; tombol kirim dikunci selama proses.

Backend, endpoint, database, CWMP, dan izin **tidak diubah**. Tidak ada dependensi baru.

## Ukuran build

| Berkas | Sebelum | Sesudah | gzip sesudah |
|---|---|---|---|
| app.js | 347.784 B | ±361,7 kB | ±110,9 kB |
| index.css | 16.969 B | ±29,6 kB | ±6,7 kB |

Tanpa pemecahan kode: server hanya menyajikan nama berkas yang sudah ditanam.

## Belum ada karena backend tidak menyediakan

- Tag pada daftar perangkat (daftar tidak mengirim tag; tersedia di detail dan saringan).
- Pengurutan kolom dan pilih banyak baris di daftar perangkat (belum pernah ada).
- Tingkat keparahan gangguan.

## Batasan

- File referensi `DESIGN-Ocean.md`, `Native-ACS-Ocean.html`, dan `Ocean-*.png` tidak tersedia.
- Referensi lain dipakai sebagai acuan prinsip, tidak disalin.

# Ringkasan redesign Nordic Blue

## Yang berubah

- Tema Ocean Teal diganti Nordic Blue terang dan gelap; font antarmuka menjadi Inter.
- Navigasi atas diganti sidebar navy: terbuka, ciut (ikon dan tooltip), atau laci di HP. Pilihannya diingat.
- Bilah atas baru: lokasi halaman, waktu data terakhir, muat ulang otomatis, dan satu tombol muat ulang untuk semua halaman.
- Dashboard: empat statistik, distribusi status, aktivitas dan Inform terbaru, tabel perangkat bermasalah selebar halaman.
- Perangkat: saringan status dan pencarian dalam satu baris; daftar lebih ringkas di HP.
- Detail: identitas dalam satu panel; tab menjadi pilihan tarik-turun di area sempit.
- Parameter: tiga panel di desktop; di HP rincian menggantikan daftar dengan tombol kembali.
- Operasi massal: isian dikelompokkan menjadi Aksi dan Target; tombol jalankan menyebut jumlah modem.
- Masuk: jalur ACS, OLT, splitter, ONT menggantikan slogan.
- Halaman admin memberi penjelasan bila dibuka peran lain.
- Istilah "Lama diam" menjadi "Terlambat".

Kode Rust, endpoint, database, CWMP, dan izin **tidak diubah**. Satu dependensi baru: `@fontsource-variable/inter` (font saja).

## Keputusan

- **Inter di dalam `app.js`.** Menambah berkas font berarti menambah rute di Rust. Font sekitar 48 kB (64 kB sebagai base64) pindah ke `app.js`, dan IBM Plex Sans (70 kB) tidak lagi diunduh.
- **Label grup bahasa Indonesia dan huruf kalimat**, menyesuaikan bahasa aplikasi dan aturan unslop.
- **Lebar sidebar berubah tanpa animasi**, supaya tabel tidak dihitung ulang tiap bingkai.

## Ukuran build

| Berkas | Sebelum | Sesudah | gzip sesudah |
|---|---|---|---|
| app.js | 374,5 kB | 453,4 kB (64 kB di antaranya font) | 169 kB |
| index.css | 29,9 kB | 38,2 kB | 8,2 kB |

Tanpa pemecahan kode: server hanya menyajikan nama berkas yang sudah ditanam.

## Belum ada karena backend tidak menyediakan

- Saringan vendor di daftar perangkat (pencarian teks tetap bisa dipakai).
- Pilih banyak baris di daftar perangkat; tindakan banyak modem ada di Operasi massal.
- Riwayat aktivitas untuk grafik tren.

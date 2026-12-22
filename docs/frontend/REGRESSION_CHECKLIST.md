# Daftar regresi

Lulus di uji otomatis peramban:

- [x] Masuk dengan akun bawaan, keluar, peringatan sandi bawaan
- [x] Tema: ganti, tersimpan, ikuti sistem
- [x] Menu navigasi dengan papan ketik; Escape mengembalikan fokus
- [x] Laci HP: fokus terkurung, Escape, menutup setelah navigasi, gulir tidak terkunci
- [x] Saringan dan posisi gulir daftar kembali setelah dari detail
- [x] Menu baris dan salin
- [x] Muat ulang gagal: data lama bertahan
- [x] Parameter: pohon, rincian, isi form ubah, pencarian
- [x] Dialog reboot: Escape tanpa mengirim
- [x] Pengaturan: tanda belum disimpan, simpan
- [x] Viewer: tanpa aksi, tanpa tab Diagnostik/Pemeliharaan, `/massal` ditolak

Alur kirim, diuji dengan modem CWMP tiruan:

- [x] Ubah konfigurasi WiFi, ping, port forwarding sampai muncul di daftar
- [x] Workflow dijadwalkan (tidak diikuti sampai selesai)
- [x] Unggah firmware, pasang firmware (masuk antrean), operasi massal (dijalankan), factory reset dan reboot (masuk antrean)
- [x] Impor GenieACS, aktifkan NBI, simpan parameter virtual, simpan aturan dan pratinjau, simpan preset
- [x] Peran operator

Belum diuji:

- [ ] Traceroute, hapus port forwarding, pemasangan firmware sampai TransferComplete
- [ ] Pembaruan dari web pada instalasi systemd
- [ ] Modem sungguhan dan Salfanet Radius

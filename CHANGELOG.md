# Changelog

## 0.4.0
- Biner **ARM64 (aarch64)** untuk Armbian/STB/Raspberry Pi 64-bit; installer dan updater memilih biner sesuai arsitektur (CI membangun dan menjalankan `--version` di bawah QEMU)
- Updater: **cadangan database SQLite otomatis** sebelum mengganti biner (`VACUUM INTO`, 5 terbaru di `/var/lib/native-acs/backups`, izin 0600; pembaruan dibatalkan bila cadangan gagal) dan **uji biner baru** (`--version`) sebelum dipasang; installer menolak biner yang tidak bisa jalan dan port CWMP yang sudah terpakai
- Perintah baru: `salfanet-acs --version`, `salfanet-acs --backup DIR`
- Status perangkat **Aktif / Stale / Offline** (≤2 jam / 2–24 jam / >24 jam): kolom `presence`, filter `?presence=`, hitungan di `/overview`
- `GET /api/v1/faults` (tugas gagal/tak diketahui, filter `device_key`, `code`) dan tab **Gangguan** di web
- `POST /api/v1/devices/{key}/tasks/clear` dan tombol **Bersihkan antrean** di halaman perangkat

## 0.3.0
- API sinkronisasi untuk klien yang menyimpan salinan data (NMS di server terpisah): ekspor bertahap `GET /api/v1/sync/{devices,parameters,state,events,tasks,attempts}` dan impor idempoten ber-`id` `POST /api/v1/sync/{tabel}` (dipakai memindahkan data dari DB NMS lama tanpa mengubah `device_id`)

## 0.2.0
- Web admin: aksi di halaman perangkat (segarkan parameter, reboot, minta koneksi, ubah parameter) dan tombol batalkan tugas
- API baru untuk klien seperti NMS: `GET /api/v1/devices/{key}/state` (nilai ternormalisasi) dan `GET /api/v1/parameters?paths=&device_keys=` (nilai path tertentu untuk banyak perangkat; tanpa rahasia)
- Dokumen kontrak integrasi: `docs/NMS_INTEGRATION.md`

## 0.1.0
- Impor Native ACS dari Salfanet NMS; mode mandiri (DB dan skema sendiri), API data perangkat, web admin, installer/uninstaller/updater, pembaruan dari web

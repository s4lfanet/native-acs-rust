# Changelog

## 0.3.0
- API sinkronisasi untuk klien yang menyimpan salinan data (NMS di server terpisah): ekspor bertahap `GET /api/v1/sync/{devices,parameters,state,events,tasks,attempts}` dan impor idempoten ber-`id` `POST /api/v1/sync/{tabel}` (dipakai memindahkan data dari DB NMS lama tanpa mengubah `device_id`)

## 0.2.0
- Web admin: aksi di halaman perangkat (segarkan parameter, reboot, minta koneksi, ubah parameter) dan tombol batalkan tugas
- API baru untuk klien seperti NMS: `GET /api/v1/devices/{key}/state` (nilai ternormalisasi) dan `GET /api/v1/parameters?paths=&device_keys=` (nilai path tertentu untuk banyak perangkat; tanpa rahasia)
- Dokumen kontrak integrasi: `docs/NMS_INTEGRATION.md`

## 0.1.0
- Impor Native ACS dari Salfanet NMS; mode mandiri (DB dan skema sendiri), API data perangkat, web admin, installer/uninstaller/updater, pembaruan dari web

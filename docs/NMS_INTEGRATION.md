# Kontrak integrasi Native ACS ↔ Salfanet NMS (mode server terpisah)

Semua endpoint memakai `Authorization: Bearer <ACS_INTERNAL_TOKEN>`. NMS cukup menjadi klien HTTP; tidak lagi membaca database ACS.

| Kebutuhan NMS | Endpoint ACS |
|---|---|
| Kesehatan, versi, status CWMP/antrean | `GET /api/v1/status`, `GET /readyz` |
| Ringkasan (jumlah perangkat/online/tugas) | `GET /api/v1/overview` |
| Daftar perangkat (cari, online, paginasi ≤1000) | `GET /api/v1/devices?q=&online=&page=&per_page=` |
| Detail + parameter non-rahasia | `GET /api/v1/devices/{device_key}?prefix=` |
| Riwayat event Inform | `GET /api/v1/devices/{device_key}/events?limit=` |
| Nilai ternormalisasi (optik, uptime, dst.) | `GET /api/v1/devices/{device_key}/state` |
| Nilai path tertentu untuk banyak perangkat (pemetaan ONU, poller) | `GET /api/v1/parameters?paths=a,b&device_keys=k1,k2` |
| Kirim perintah (refresh, set, reboot, add/delete object, factory reset) | `POST /api/v1/tasks` |
| Daftar/detail/batalkan tugas | `GET /api/v1/tasks`, `GET /api/v1/tasks/{id}`, `POST /api/v1/tasks/{id}/cancel` |
| Connection Request | `POST /api/v1/devices/{id}/connection-request` |
| Persetujuan perangkat baru | `GET /api/v1/enrolment`, `POST /api/v1/enrolment/approve`, `POST /api/v1/enrolment/dismiss` |
| Profil vendor | `GET /api/v1/profiles`, `GET /api/v1/profiles/{key}` |
| Pembaruan ACS | `GET|POST /api/v1/system/update` |

Catatan:
- Nilai parameter rahasia (`secret = true`) tidak pernah dikembalikan; password/PSK di payload tugas dienkripsi dengan `CREDENTIAL_ENCRYPTION_KEY` (isi sama di NMS bila NMS ikut membuat tugas berisi rahasia, atau kirim lewat API ini saja).
- `device_key` (`OUI-ProductClass-Serial`) adalah pengenal stabil lintas server; `id` integer hanya berlaku di satu database ACS. Tabel milik NMS (pemetaan ONU, label, tag, preset, workflow) harus merujuk `device_key`, bukan `id`.
- Jendela online: Inform terakhir ≤ 2 jam.
- Jaringan: port admin (7549) hanya untuk NMS/IP tepercaya; port CWMP (7547) untuk modem.

## Keputusan desain: NMS menyimpan salinan (mirror) dengan `id` yang sama

Sekitar 19 modul NMS membaca tabel `acs_*` lewat ORM, dan tabel NMS (pemetaan ONU, label, tag, workflow, preset) merujuk `acs_devices.id`. Mengganti semuanya menjadi panggilan HTTP per baris berisiko dan lambat. Karena itu:

- ACS adalah **sumber kebenaran** dan pemberi `id`. NMS tetap punya tabel `acs_*` lokal sebagai **salinan baca** yang diisi pekerja sinkronisasi (mode remote) lewat `GET /api/v1/sync/{tabel}` (waktu perubahan + tumpang-tindih, upsert menurut `id`). Modul NMS tidak perlu berubah.
- Semua **perintah** (tugas, Connection Request, persetujuan perangkat) lewat HTTP ke ACS (`acs_client`), bukan tulis ke tabel lokal.
- **Migrasi** = salin tabel NMS ke ACS dengan `POST /api/v1/sync/{tabel}` (urutan `devices → parameters → state → events → tasks → attempts`, `id` dipertahankan), lalu NMS beralih ke mode remote; salinan lokal terus dipakai sehingga `device_id` tetap valid.
- Konsekuensi: data di NMS tertunda sesuai interval sinkron (bawaan 30–60 detik); tidak real-time.

Parameter `since` memakai waktu UTC `YYYY-MM-DD HH:MM:SS` dari `server_time` respons sebelumnya (kurangi ±60 detik sebagai tumpang-tindih). Tabel tanpa waktu perubahan (`events`, `attempts`) memakai `after_id`.

## Yang masih perlu dikerjakan di sisi NMS (tahap berikutnya)
1. Pengaturan mode remote di NMS (URL + token + tes koneksi), `acs_client` memakai pengaturan itu.
2. Pekerja sinkronisasi (tarik `sync/*` ke tabel lokal, status terakhir sinkron di UI).
3. Skrip migrasi satu kali NMS → ACS (idempoten, ada cadangan DB dan rollback).
4. Supervisor/installer NMS: mode remote tidak menjalankan biner ACS lokal.
5. Setelah stabil: lepas `acs/` dan supervisor dari NMS.

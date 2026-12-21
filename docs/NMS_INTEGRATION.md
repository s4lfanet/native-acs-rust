# Kontrak integrasi Native ACS ↔ Salfanet NMS (mode server terpisah)

Semua endpoint memakai `Authorization: Bearer <ACS_INTERNAL_TOKEN>`. NMS cukup menjadi klien HTTP; tidak lagi membaca database ACS.

| Kebutuhan NMS | Endpoint ACS |
|---|---|
| Kesehatan, versi, status CWMP/antrean | `GET /api/v1/status`, `GET /readyz` |
| Ringkasan (jumlah perangkat/online/tugas) | `GET /api/v1/overview` |
| Daftar perangkat (cari, online, paginasi ≤200) | `GET /api/v1/devices?q=&online=&page=&per_page=` |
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

## Yang masih perlu dikerjakan di sisi NMS (tahap berikutnya)
1. Lapisan `AcsBackend` di NMS (mode lokal = baca DB seperti sekarang, mode remote = HTTP ke tabel di atas), pengaturan URL+token+tes koneksi di halaman Native ACS.
2. Ganti ±19 modul backend yang membaca tabel `acs_*` langsung agar lewat `AcsBackend`.
3. Pindahkan referensi `device_id` di tabel milik NMS ke `device_key`.
4. Skrip migrasi data (perangkat, parameter, tugas) dari DB NMS ke ACS, idempoten, dengan cadangan dan rollback.
5. Setelah stabil: lepas `acs/` dan supervisor dari NMS.

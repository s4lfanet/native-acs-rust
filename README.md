# Native ACS (salfanet-acs) — TR-069/CWMP ACS berbasis Rust

Repo ini adalah rumah baru Native ACS, yang akan menjadi **aplikasi tersendiri di server terpisah** dari Salfanet NMS.

**Status migrasi:** kode, tes, profil, skema, dan dokumentasi sudah disalin dari `s4lfanet/nms-ztec320` (folder `acs/`). Salinan di NMS **masih dipakai dan tidak diubah** sampai versi mandiri siap; setelah itu baru dilepas dari NMS. Saat ini layanan masih memakai database bersama dengan NMS (lihat bagian *Menjalankan*). Dokumen di `docs/` ditulis saat ACS masih bagian NMS, jadi sebagian rujukan (mis. `backend/`, Alembic) masih mengacu ke NMS.

Layanan Rust terpisah untuk Salfanet NMS. Rancangan lengkap:
`docs/acs/INTEGRATION_ARCHITECTURE.md`; status per fase:
`docs/acs/IMPLEMENTATION_PROGRESS.md`.

**Status saat ini (Phase 10): protokol CWMP, penyimpanan Inform, antrean tugas.**
Inform disimpan ke tabel `acs_*` di DB NMS; tugas dari `POST /api/v1/tasks`
dikirim ke perangkat lewat Connection Request, atau pada Inform berikutnya bila modem tidak bisa dipanggil. Belum dipasang otomatis oleh installer, Docker, atau paket
Windows (Phase 15), jadi tidak berpengaruh pada instalasi produksi.
Rincian protokol: `docs/acs/CWMP_PROTOCOL_IMPLEMENTATION.md`.

## Pasang, perbarui, copot (mode mandiri)

Server Linux x86_64 atau aarch64 (ARM64) dengan systemd, sebagai root:

```bash
curl -fsSL https://raw.githubusercontent.com/s4lfanet/native-acs-rust/main/deploy/install.sh | sudo bash
```

Opsi: `--version X.Y.Z`, `--cwmp-port 7547`, `--admin-bind 0.0.0.0:7549`. Installer membuat user `native-acs`, database SQLite sendiri di `/var/lib/native-acs/acs.db` (skema dibuat otomatis), konfigurasi di `/etc/native-acs/native-acs.env` (token admin dan kredensial CWMP dibuat acak dan ditampilkan sekali), dan layanan `native-acs`. Aman dijalankan ulang: konfigurasi dan data tidak ditimpa.

- **Web admin:** `http://IP-SERVER:7549/` — masuk dengan `admin` / `admin12345`, lalu ganti sandinya. Ada Beranda, Perangkat (cari, filter Aktif/Stale/Offline, detail, parameter), Tugas, Gangguan, dan Pembaruan.
- **URL ACS untuk modem/OLT:** `http://IP-SERVER:7547/` dengan user `acs` dan password dari installer.
- **Perbarui:** dari web (menu *Pembaruan* → *Perbarui sekarang*) atau `sudo -u native-acs /opt/native-acs/bin/native-acs-update --apply`. Rilis diunduh dari GitHub Releases repo ini, SHA-256 diverifikasi, biner diganti atomik, lalu layanan restart sendiri. Sebelum mengganti biner, updater menguji biner baru dan mencadangkan database SQLite ke `/var/lib/native-acs/backups` (5 terbaru; PostgreSQL: gunakan `pg_dump`). Kembali ke versi sebelumnya: `native-acs-update --rollback` lalu `systemctl restart native-acs`.
- **Copot:** `sudo /opt/native-acs/bin/native-acs-uninstall` (config dan data disimpan) atau tambahkan `--purge` untuk menghapus semuanya.
- **Keamanan:** batasi port admin (7549) hanya untuk IP tepercaya atau taruh di belakang reverse proxy TLS; CWMP (7547) memakai HTTP + Basic auth tanpa TLS kecuali Tian menaruh proxy TLS di depannya.

Variabel tambahan mode mandiri: `ACS_AUTO_SCHEMA=1` (buat file DB dan tabel bila belum ada; versi skema dicatat di `acs_schema_meta`) dan `ACS_UPDATE_SCRIPT` (jalur skrip pembaruan; tanpa ini tombol pembaruan di web nonaktif).

Rilis: *Actions → Release → Run workflow*, isi versi sama dengan `Cargo.toml`.

### API data (Bearer `ACS_INTERNAL_TOKEN`)

`GET /api/v1/overview`, `GET /api/v1/devices?q=&online=&presence=active|stale|offline&page=&per_page=`, `GET /api/v1/faults?device_key=&code=`, `POST /api/v1/devices/{key}/tasks/clear`, `GET /api/v1/devices/{device_key}?prefix=`, `GET /api/v1/devices/{device_key}/events`, `GET /api/v1/devices/{device_key}/state`, `GET /api/v1/parameters?paths=&device_keys=`, `GET|POST /api/v1/system/update`, `POST /api/v1/auth/login|logout|password`, `GET /api/v1/auth/me`, `GET|POST /api/v1/users`, `PATCH|DELETE /api/v1/users/{id}`. Kontrak lengkap untuk NMS: `docs/NMS_INTEGRATION.md`. Nilai parameter rahasia tidak pernah dikembalikan.

## Menjalankan (mode terpadu dengan NMS)

```bash
cargo build --release
ACS_INTERNAL_TOKEN=$(openssl rand -hex 16) \
DATABASE_URL=sqlite:////opt/salfanet-nms/backend/instance/nms.db \
./target/release/salfanet-acs
```

`DATABASE_URL` memakai format yang sama dengan NMS (SQLAlchemy). SQLite dibuka
`mode=rw` — layanan tidak pernah membuat file DB baru dan tidak menjalankan
migrasi. Tabel `acs_*` dibuat NMS (`db.create_all()` saat start, atau Alembic);
`/readyz` melapor `reason: schema` bila belum ada. Setelah mengubah model ACS di
`backend/models.py`, perbarui DDL uji: `cd backend && python acs_schema.py`.

## Konfigurasi

| Variabel | Bawaan | Keterangan |
|---|---|---|
| `ACS_INTERNAL_TOKEN` | — (wajib, ≥24 karakter) | Token Bearer untuk `/api/v1/*` dan `/metrics` |
| `ACS_DATABASE_URL` / `DATABASE_URL` | — (wajib) | `sqlite:////abs/path.db` atau `postgresql://…` |
| `ACS_INTERNAL_BIND` | `127.0.0.1:7549` | Hanya loopback, kecuali `ACS_INTERNAL_ALLOW_NON_LOOPBACK=1` |
| `ACS_DB_MAX_CONNECTIONS` | 5 | 1–64 |
| `ACS_REQUEST_TIMEOUT_SECS` | 30 | 1–600 |
| `ACS_MAX_CONCURRENT` | 256 | Batas permintaan bersamaan |
| `ACS_MAX_BODY_BYTES` | 1048576 | Batas ukuran body |
| `ACS_SHUTDOWN_GRACE_SECS` | 20 | Waktu tunggu penutupan pool saat berhenti |
| `ACS_LOG_FORMAT` | teks | `json` untuk log terstruktur |
| `ACS_LOG` | `info` | Filter `tracing` (mis. `debug`) |
| `CREDENTIAL_ENCRYPTION_KEY` / `SECRET_KEY` | — | Kunci yang sama dengan NMS; untuk mengenkripsi password/PSK di payload tugas. Tanpa ini, tugas berisi rahasia ditolak. |
| `ACS_CWMP_BIND` | — (nonaktif) | Alamat endpoint CWMP untuk modem, mis. `0.0.0.0:7547` |
| `ACS_CWMP_USERNAME` / `ACS_CWMP_PASSWORD` | — | Basic auth CPE → ACS (isi keduanya atau tidak sama sekali) |
| `ACS_CWMP_SESSION_TIMEOUT_SECS` | 30 | Sesi idle ditutup (5–600) |
| `ACS_CWMP_MAX_SESSIONS` | 10000 | Inform baru ditolak 503 bila penuh |
| `ACS_CWMP_MAX_RPCS_PER_SESSION` | 256 | Batas permintaan ACS per sesi |
| `ACS_ENROLMENT` | `open` | `known_only` = hanya perangkat yang sudah ada/disetujui; yang baru ditolak 403 dan masuk daftar tunggu |
| `ACS_CWMP_INFORMS_PER_MIN` | 20 | Inform (awal sesi) per menit per IP; lebih → 429. `0` = mati (perhatikan CPE di balik NAT bersama) |
| `ACS_CWMP_AUTH_FAIL_MAX` | 10 | Kredensial salah sebanyak ini dalam 10 menit → IP diblokir. `0` = mati |
| `ACS_CWMP_AUTH_BLOCK_SECS` | 600 | Lama blokir (10–86400) |
| `ACS_CR_USERNAME` / `ACS_CR_PASSWORD` | — | Satu akun Connection Request untuk semua modem (isi keduanya). Kosong: pakai akun milik modem; bila ditolak, ACS memasang akunnya sendiri |
| `ACS_CR_ENABLED` | `1` | `0` mematikan Connection Request; tugas menunggu Inform |
| `ACS_CR_ALLOW_CIDRS` | — | Bila diisi, tujuan CR WAJIB di salah satu CIDR (mis. jaringan manajemen) |
| `ACS_CR_DENY_CIDRS` | — | CIDR yang selalu ditolak |
| `ACS_CR_REQUIRE_PEER_MATCH` | `1` | IP di URL CR harus sama dengan IP asal Inform terakhir; `0` untuk mematikan |
| `ACS_CR_TIMEOUT_SECS` | 5 | 1–30 |
| `ACS_CR_MIN_INTERVAL_SECS` | 3 | Jeda minimum CR ke perangkat yang sama |

Konfigurasi tidak valid → keluar kode 2 dengan pesan yang jelas.

## Endpoint

| Path | Auth | Isi |
|---|---|---|
| `GET /healthz` | — | `ok` bila proses hidup |
| `GET /readyz` | — | 200 bila `SELECT 1` ke DB berhasil, 503 bila tidak (detail error hanya di log) |
| `GET /metrics` | Bearer | Format teks Prometheus |
| `GET /api/v1/status` | Bearer | Versi, uptime, status DB, status endpoint CWMP |
| `POST /api/v1/tasks` | Bearer | Buat tugas: `{"device_key", "request": {"rpc": "GetParameterValues", "names": [...]}, "priority", "expires_in_secs", "max_attempts", "idempotency_key", "created_by"}` |
| `GET /api/v1/tasks?device_key=&status=&limit=` | Bearer | Daftar tugas (rahasia disamarkan) |
| `GET /api/v1/tasks/{id}` | Bearer | Detail + hasil RPC |
| `POST /api/v1/tasks/{id}/cancel` | Bearer | Hanya untuk status `queued` (409 bila tidak) |
| `POST /api/v1/devices/{id}/connection-request` | Bearer | Minta modem segera membuka sesi; hasil `sent/auth_failed/unreachable/http_error/blocked/throttled/no_url/not_configured` |
| `GET /api/v1/enrolment` | Bearer | Kebijakan + daftar tunggu `known_only` |
| `POST /api/v1/enrolment/approve` | Bearer | `{"device_key"}` dari daftar tunggu, atau `{"oui","product_class","serial_number"}` untuk mendaftarkan lebih dulu |
| `POST /api/v1/enrolment/dismiss` | Bearer | Hapus entri daftar tunggu |
| `POST /` (port CWMP) | Basic opsional | Endpoint TR-069 untuk modem |

Keamanan: lihat `docs/acs/SECURITY_AUDIT.md`.

## Pemeriksaan (sama dengan CI)

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked          # tes PostgreSQL aktif bila ACS_TEST_POSTGRES_URL diset
cargo build --release --locked
cargo audit
```

## Akun & peran (web admin)
Masuk pertama kali dengan nama pengguna `admin` dan kata sandi `admin12345`, lalu ganti di menu **Akun saya** (peringatan tampil sampai diganti). Akun bawaan hanya dibuat bila belum ada akun sama sekali. Karena sandinya umum, batasi port admin sejak awal.

Lupa sandi: jalankan di server (ganti `PREFIX` bila pemasangan Anda lain), lalu masuk lagi dengan sandi bawaan:

```
sudo -u native-acs sh -c 'set -a; . /etc/native-acs/native-acs.env; /opt/native-acs/bin/native-acs --reset-admin'
```

`ACS_INTERNAL_TOKEN` tetap ada hanya untuk integrasi mesin (API/NMS), bukan untuk login web.

| Peran | Boleh |
| --- | --- |
| admin | semua: akun, pembaruan, data sinkronisasi |
| operator | melihat + aksi operasional (tugas, reboot, bersihkan antrean, connection request) |
| viewer | hanya melihat |

Kata sandi minimal 10 karakter (Argon2id). Sesi berakhir setelah 7 hari tidak dipakai. Lima kali salah berturut-turut mengunci login 15 menit untuk kombinasi IP + nama pengguna (di belakang reverse proxy, IP yang terlihat adalah IP proxy). Mengubah peran, status, atau kata sandi mengakhiri semua sesi akun tersebut. Akun hanya ada di mode mandiri (`ACS_AUTO_SCHEMA=1`); pada mode terpadu dengan NMS hanya token admin yang dipakai. Pasang TLS (reverse proxy) sebelum membuka port admin ke jaringan yang tidak tepercaya.

## Otomasi (mode mandiri)

- **Provision** menentukan nilai yang harus dimiliki modem. Variabel: `{root}`, `{acs_url}` (halaman Pengaturan), `{acs_user}`/`{acs_pass}`, `{cr_user}`/`{cr_pass}` (konfigurasi server), `{wan_name}`, dan variabel buatan sendiri.
- **Preset** menjalankan aksi saat modem mengirim event. Riwayat event lama tidak diputar ulang.
- Aturan dan preset baru **nonaktif** dan mode `dry_run`. Tidak ada yang ditulis ke modem sebelum diaktifkan dengan mode `apply`.
- Putaran berjalan tiap 60 detik. Ambil parameter otomatis bawaan tiap 6 jam (0 = mati).

## NBI (kompatibel GenieACS)

Aktifkan di **Pengaturan → NBI**, lalu isi di aplikasi klien: alamat `http://SERVER:PORT/nbi`, nama pengguna bebas, kata sandi yang ditampilkan.
Didukung: `GET /devices` (query sebagian + projection), tugas (`getParameterValues`, `refreshObject`, `setParameterValues`, `reboot`, `addObject`, `deleteObject`), tag, `GET /tasks`, `DELETE /tasks/{id}`, `GET /faults`.
Tidak didukung: factory reset, download firmware, hapus perangkat, preset/provision/file GenieACS.

## Firmware dan aksi massal (admin)

1. Isi **Pengaturan → URL ACS untuk modem** (alamat server dan port CWMP, mis. `http://10.0.0.1:7547`).
2. Unggah berkas di **Firmware**; isi model persis seperti product class modem.
3. Jalankan dari **Aksi massal** atau kartu **Pemeliharaan** di halaman modem.

Berkas disimpan di subfolder `firmware` pada folder database (ubah dengan `ACS_DATA_DIR`). "Selesai" berarti modem sudah melaporkan TransferComplete tanpa galat.

## Pindah dari GenieACS

1. Di server GenieACS: `curl http://127.0.0.1:7557/devices -o devices.json`
2. Di Native ACS: **Pengaturan → Impor dari GenieACS**.
3. Ubah URL ACS di modem ke server ini. Preset dan provision GenieACS dibuat ulang lewat **Provision** dan **Preset**.

## Web admin
Front end terpisah dari back end: sumbernya di `frontend/` (React + TypeScript + Vite), aturan tampilan di [DESIGN.md](DESIGN.md).

```sh
cd frontend && npm ci
ACS_API=http://127.0.0.1:7549 npm run dev   # pengembangan, /api diteruskan ke back end
npm run build                                # wajib sebelum commit: frontend/dist ditanam ke binary
```
Server produksi tidak memerlukan Node: `frontend/dist` sudah ikut di dalam binary.

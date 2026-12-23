# Native ACS (salfanet-acs) — TR-069/CWMP ACS berbasis Rust

Repo ini adalah rumah baru Native ACS, yang akan menjadi **aplikasi tersendiri di server terpisah** dari Salfanet NMS.

Berjalan sebagai aplikasi mandiri di server sendiri. Salfanet NMS terhubung lewat API internal ([docs/NMS_INTEGRATION.md](docs/NMS_INTEGRATION.md)); ACS bawaan di NMS sudah dibuang.

- [Installer](#installer): pasang di server baru
- [Update](#update): naikkan atau turunkan versi
- [Uninstaller](#uninstaller): copot dari server
- [Setelah terpasang](#setelah-terpasang): login, URL ACS, keamanan

| Skrip | Sumber di repo | Lokasi setelah terpasang |
|---|---|---|
| Installer | `deploy/install.sh` | dijalankan langsung dari GitHub |
| Update | `deploy/native-acs-update.sh` | `/opt/native-acs/bin/native-acs-update` |
| Uninstaller | `deploy/uninstall.sh` | `/opt/native-acs/bin/native-acs-uninstall` |

Semua perintah di bawah dijalankan sebagai **root**.

## Installer

**Syarat:** Linux x86_64 atau aarch64 (ARM64) dengan systemd, `curl`, dan akses ke GitHub.

```bash
curl -fsSL https://raw.githubusercontent.com/s4lfanet/native-acs-rust/main/deploy/install.sh | bash
```

Bila bukan root, ganti `| bash` dengan `| sudo bash`.

**Opsi** (ditulis setelah `bash -s --`):

```bash
curl -fsSL https://raw.githubusercontent.com/s4lfanet/native-acs-rust/main/deploy/install.sh | bash -s -- --cwmp-port 7547 --admin-bind 0.0.0.0:7549
```

| Opsi | Bawaan | Fungsi |
|---|---|---|
| `--version X.Y.Z` | rilis terbaru | Pasang versi tertentu |
| `--cwmp-port PORT` | `7547` | Port yang dipakai modem |
| `--admin-bind IP:PORT` | `0.0.0.0:7549` | Alamat web admin dan API |
| `--repo owner/repo` | `s4lfanet/native-acs-rust` | Ambil rilis dari repo lain |

**Yang dilakukan installer:**

1. Mengunduh biner rilis, memeriksa SHA-256, dan menguji bahwa biner bisa jalan.
2. Membuat user layanan `native-acs`.
3. Membuat konfigurasi `/etc/native-acs/native-acs.env` berisi token mesin, kata sandi CWMP, dan kunci enkripsi acak.
4. Memasang layanan systemd `native-acs`, menjalankannya, dan menunggu sampai siap.
5. Menampilkan URL dan kredensial. **Catat saat itu juga.**

| Isi | Lokasi |
|---|---|
| Biner dan skrip | `/opt/native-acs/bin/` |
| Konfigurasi | `/etc/native-acs/native-acs.env` |
| Database, cadangan, firmware | `/var/lib/native-acs/` |

**Dijalankan ulang:** aman. Konfigurasi dan data tidak ditimpa; biner, skrip, dan unit layanan diperbarui. `--cwmp-port` dan `--admin-bind` hanya berlaku saat konfigurasi pertama dibuat; setelah itu ubah di berkas konfigurasi lalu `systemctl restart native-acs`.

### Login web admin

Buka `http://IP-SERVER:7549/`.

| | |
|---|---|
| Username | `admin` |
| Password | `admin12345` |

**Segera ganti** di menu **Akun saya**; peringatan tampil sampai diganti. Password baru minimal 10 karakter.

- Akun bawaan hanya dibuat bila belum ada akun sama sekali. Menjalankan installer lagi atau update tidak mengubah akun dan password yang sudah ada.
- Lima kali salah password berturut-turut mengunci login 15 menit.
- Akun tambahan (admin, operator, viewer) dibuat dari web, lihat [Akun & peran](#akun--peran-web-admin).

**Lupa password**, jalankan di server. Akun `admin` aktif lagi dengan password bawaan:

```bash
runuser -u native-acs -- sh -c 'set -a; . /etc/native-acs/native-acs.env; /opt/native-acs/bin/native-acs --reset-admin'
```

Login web berbeda dengan dua kredensial lain yang dibuat installer:

| Kredensial | Dipakai untuk |
|---|---|
| `admin` + password | masuk web admin |
| `acs` + password CWMP | diisi di modem/OLT |
| Token mesin | integrasi API, mis. Salfanet NMS |

Password CWMP dan token mesin ditampilkan saat instalasi pertama dan tersimpan di `/etc/native-acs/native-acs.env` (`ACS_CWMP_PASSWORD`, `ACS_INTERNAL_TOKEN`).

## Update

### Dari web (disarankan)

Menu **Pembaruan** → **Perbarui sekarang**. Layanan restart sendiri setelah selesai.

### Dari terminal

```bash
# cek apakah ada versi baru
runuser -u native-acs -- /opt/native-acs/bin/native-acs-update --check

# pasang versi terbaru, lalu jalankan ulang layanan
runuser -u native-acs -- /opt/native-acs/bin/native-acs-update --apply
systemctl restart native-acs
```

**Yang dilakukan updater:** mengunduh rilis terbaru, memeriksa SHA-256, menguji biner baru, mencadangkan database SQLite ke `/var/lib/native-acs/backups` (5 terbaru), lalu mengganti biner secara atomik. Bila salah satu langkah gagal, versi lama tetap dipakai. Untuk PostgreSQL, cadangkan sendiri dengan `pg_dump`.

Updater hanya mengganti **biner**. Untuk memperbarui skrip update, uninstaller, atau unit layanan, jalankan ulang [installer](#installer).

### Kembali ke versi sebelumnya

```bash
runuser -u native-acs -- /opt/native-acs/bin/native-acs-update --rollback
systemctl restart native-acs
```

Rollback mengembalikan biner saja, database tidak diubah.

## Uninstaller

Ada dua pilihan. Skrip meminta konfirmasi sebelum berjalan.

### Copot, data disimpan

```bash
/opt/native-acs/bin/native-acs-uninstall
```

Menghentikan layanan serta menghapus biner dan unit systemd. Konfigurasi (`/etc/native-acs`), data (`/var/lib/native-acs`), dan user `native-acs` tetap ada, sehingga pasang ulang akan memakainya lagi.

### Hapus semuanya

```bash
/opt/native-acs/bin/native-acs-uninstall --purge
```

Selain langkah di atas, menghapus konfigurasi, database, **cadangan**, firmware, dan user layanan. **Tidak bisa dibatalkan.** Salin dulu `/var/lib/native-acs` dan `/etc/native-acs` bila masih diperlukan.

| Opsi | Fungsi |
|---|---|
| `--purge` | Hapus juga konfigurasi, data, dan user layanan |
| `--yes` atau `-y` | Tanpa pertanyaan konfirmasi |

## Setelah terpasang

- **Web admin:** lihat [Login web admin](#login-web-admin).
- **URL ACS untuk modem/OLT:** `http://IP-SERVER:7547/` dengan user `acs` dan kata sandi dari installer.
- **Cek layanan:** `systemctl status native-acs` dan `journalctl -u native-acs -n 50`.
- **Keamanan:** batasi port admin (7549) hanya untuk IP tepercaya atau taruh di belakang reverse proxy TLS. CWMP (7547) memakai HTTP + Basic auth tanpa TLS kecuali ada proxy TLS di depannya.

Variabel tambahan mode mandiri: `ACS_AUTO_SCHEMA=1` (buat file DB dan tabel bila belum ada; versi skema dicatat di `acs_schema_meta`) dan `ACS_UPDATE_SCRIPT` (jalur skrip pembaruan; tanpa ini tombol pembaruan di web nonaktif).

Rilis: *Actions → Release → Run workflow*, isi versi sama dengan `Cargo.toml`.

### API data (Bearer `ACS_INTERNAL_TOKEN`)

`GET /api/v1/overview`, `GET /api/v1/devices?q=&online=&presence=active|stale|offline&page=&per_page=`, `GET /api/v1/faults?device_key=&code=`, `POST /api/v1/devices/{key}/tasks/clear`, `GET /api/v1/devices/{device_key}?prefix=`, `GET /api/v1/devices/{device_key}/events`, `GET /api/v1/devices/{device_key}/state`, `GET /api/v1/parameters?paths=&device_keys=`, `GET|POST /api/v1/system/update`, `POST /api/v1/auth/login|logout|password`, `GET /api/v1/auth/me`, `GET|POST /api/v1/users`, `PATCH|DELETE /api/v1/users/{id}`. Kontrak lengkap untuk NMS: `docs/NMS_INTEGRATION.md`. Nilai parameter rahasia tidak pernah dikembalikan.

### Cloudflare Tunnel (akses dari luar tanpa IP publik)

Menu **Pengaturan > Cloudflare Tunnel** (admin, mode mandiri):

1. Di Cloudflare Zero Trust buat tunnel jenis *Cloudflared*, salin tokennya.
2. Tempel token di halaman itu lalu klik **Hubungkan**.
3. Di tunnel tersebut tambahkan *public hostname* dengan service `http://localhost:7549` (port admin ACS).

ACS mengunduh `cloudflared` resmi (dicek SHA-256) ke folder biner ACS, menjalankannya, dan menyalakannya lagi setelah restart. Token disimpan terenkripsi. Yang dibuka hanya web/API, bukan CWMP. Untuk memakai biner `cloudflared` sendiri, isi `ACS_CLOUDFLARED=/jalur/cloudflared`. Disarankan menambah Cloudflare Access di depan hostname tersebut.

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

Kata sandi minimal 10 karakter (Argon2id). Sesi berakhir setelah 7 hari tidak dipakai. Lima kali salah berturut-turut mengunci login 15 menit untuk kombinasi IP + nama pengguna (lewat Cloudflare Tunnel dipakai IP asli pengunjung; di belakang reverse proxy lain, IP yang terlihat adalah IP proxy). Mengubah peran, status, atau kata sandi mengakhiri semua sesi akun tersebut. Akun hanya ada di mode mandiri (`ACS_AUTO_SCHEMA=1`); pada mode terpadu dengan NMS hanya token admin yang dipakai. Pasang TLS (reverse proxy) sebelum membuka port admin ke jaringan yang tidak tepercaya.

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
